// The reference: telegram-bot-api's and TDLib's own functions at their pins,
// run in process and offline, answering each request with the verdict line
// the pinned code gives, without marks, which only Verdigram raises.

// Client.cpp compiles whole in this file, where its private nested classes
// are complete.
#include "telegram-bot-api/Client.cpp"

#include "telegram-bot-api/Query.h"

#include "td/telegram/AuthManager.h"
#include "td/telegram/DialogId.h"
#include "td/telegram/Global.h"
#include "td/telegram/InputMessageText.h"
#include "td/telegram/MessageContent.h"
#include "td/telegram/MessageContentDupType.h"
#include "td/telegram/MessageCopyOptions.h"
#include "td/telegram/MessageEntity.h"
#include "td/telegram/MessageId.h"
#include "td/telegram/MessagesManager.h"
#include "td/telegram/MessageTopic.h"
#include "td/telegram/net/NetQueryStats.h"
#include "td/telegram/OptionManager.h"
#include "td/telegram/Td.h"
#include "td/telegram/td_api.h"
#include "td/telegram/TdCallback.h"
#include "td/telegram/telegram_api.h"
#include "td/telegram/UserId.h"
#include "td/telegram/UserManager.h"

#include "td/actor/actor.h"
#include "td/actor/ConcurrentScheduler.h"

#include "td/utils/buffer.h"
#include "td/utils/common.h"
#include "td/utils/Gzip.h"
#include "td/utils/JsonBuilder.h"
#include "td/utils/logging.h"
#include "td/utils/misc.h"
#include "td/utils/port/IPAddress.h"
#include "td/utils/Promise.h"
#include "td/utils/Slice.h"
#include "td/utils/Status.h"

#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <iostream>
#include <memory>
#include <string>
#include <utility>

namespace reference {

namespace td_api = td::td_api;
namespace telegram_api = td::telegram_api;
using telegram_bot_api::Client;
using telegram_bot_api::PromiseDeleter;
using telegram_bot_api::PromisedQueryPtr;
using telegram_bot_api::Query;

// The names in an explicit instantiation escape access checks
// ([temp.spec.general]/6), so instantiating Steal with a private member hands
// its address to get(Tag), which the tag declares and argument-dependent
// lookup finds.
template <class Tag, typename Tag::type Member>
struct Steal {
  friend typename Tag::type get(Tag) {
    return Member;
  }
};

// A member whose type names a private type, such as MessagesManager's
// MessageInfo, escapes the same way: the friend's return type is deduced, so
// nothing outside the instantiation names the type.
template <class Tag, class Type, Type Member>
struct StealDeduced {
  friend auto get_deduced(Tag) {
    return Member;
  }
};

struct GetInputMessageText {
  using type = td::Result<td_api::object_ptr<td_api::inputMessageText>> (*)(const Query *);
  friend type get(GetInputMessageText);
};
template struct Steal<GetInputMessageText, &Client::get_input_message_text>;

struct GetCaption {
  using type = td::Result<td_api::object_ptr<td_api::formattedText>> (*)(const Query *);
  friend type get(GetCaption);
};
template struct Steal<GetCaption, &Client::get_caption>;

// The overload Client::on_cmd reports a handler's Status with.
struct FailQueryWithError {
  using type = void (*)(PromisedQueryPtr, td::int32, td::CSlice, td::CSlice);
  friend type get(FailQueryWithError);
};
template struct Steal<FailQueryWithError, &Client::fail_query_with_error>;

// The overload TdOnSendMessageCallback reports TDLib's error with.
struct FailQueryWithTdError {
  using type = void (*)(PromisedQueryPtr &&, td_api::object_ptr<td_api::error>, td::CSlice);
  friend type get(FailQueryWithTdError);
};
template struct Steal<FailQueryWithTdError, &Client::fail_query_with_error>;

struct ParseTelegramApiMessage {
  friend auto get_deduced(ParseTelegramApiMessage);
};
template struct StealDeduced<ParseTelegramApiMessage,
                             decltype(&td::MessagesManager::parse_telegram_api_message),
                             &td::MessagesManager::parse_telegram_api_message>;

struct ParseEphemeralMessage {
  friend auto get_deduced(ParseEphemeralMessage);
};
template struct StealDeduced<ParseEphemeralMessage,
                             decltype(&td::MessagesManager::parse_ephemeral_message),
                             &td::MessagesManager::parse_ephemeral_message>;

// A bot's login needs Telegram's servers, so the driver sets what the login
// would: the bot's flag, the authorization state, without which TDLib drops a
// received message's media (td/telegram/MessageContent.cpp,
// get_message_content()), and TDLib's own ID (td/telegram/UserManager.cpp,
// UserManager::on_get_user()).
struct AuthManagerIsBot {
  using type = bool td::AuthManager::*;
  friend type get(AuthManagerIsBot);
};
template struct Steal<AuthManagerIsBot, &td::AuthManager::is_bot_>;
struct AuthManagerState {
  friend auto get_deduced(AuthManagerState);
};
template struct StealDeduced<AuthManagerState, decltype(&td::AuthManager::state_),
                             &td::AuthManager::state_>;
struct AuthManagerStateOk {
  friend auto get_deduced(AuthManagerStateOk);
};
template struct StealDeduced<AuthManagerStateOk, td::AuthManager::State,
                             td::AuthManager::State::Ok>;
struct UserManagerSetMyId {
  using type = void (td::UserManager::*)(td::UserId);
  friend type get(UserManagerSetMyId);
};
template struct Steal<UserManagerSetMyId, &td::UserManager::set_my_id>;

// A private nested type escapes the same way, named only as a template
// argument: the friend writes the entities with the server's own writer
// (telegram-bot-api/Client.cpp, Client::JsonMessage::store()).
template <class Tag, class Entities>
struct StealEntitiesWriter {
  friend void write_entities(Tag, td::JsonObjectScope &object,
                             const td::vector<td_api::object_ptr<td_api::textEntity>> &entities) {
    object("entities", Entities(entities, nullptr));
  }
};
struct WriteEntities {
  friend void write_entities(WriteEntities, td::JsonObjectScope &object,
                             const td::vector<td_api::object_ptr<td_api::textEntity>> &entities);
};
template struct StealEntitiesWriter<WriteEntities, Client::JsonVectorEntities>;

// The private chat every request is sent to.
constexpr td::int64 CHAT_USER_ID = 1234567890;

// The bot's own ID, as in Verdigram's check.
constexpr td::int64 BOT_USER_ID = 987654321;

// The options the server sets to true before its parameters
// (telegram-bot-api/Client.cpp, Client::on_update_authorization_state()).
const char *const SERVER_OPTIONS[] = {"disable_network_statistics",
                                      "disable_time_adjustment_protection",
                                      "ignore_file_names",
                                      "ignore_inline_thumbnails",
                                      "reuse_uploaded_photos_by_hash",
                                      "store_all_files_in_files_directory",
                                      "use_storage_optimizer"};

constexpr std::uint64_t SET_PARAMETERS_ID = 1;

// A file each media send names by its URL, which TDLib registers without a
// download (td/telegram/files/FileManager.cpp,
// FileManager::from_persistent_id()).
const char *const FILE_URL = "https://example.com/file.jpg";
const char *const LIVE_PHOTO_URL = "https://example.com/live.mp4";

enum class Media {
  Animation,
  Audio,
  Document,
  LivePhoto,
  Photo,
  Video,
  Voice,
  PaidMedia,
  Widget,
  SharedWidget
};

struct MediaSend {
  const char *method;
  Media media;
};

// Each media send under the name the server looks it up by.
const MediaSend MEDIA_SENDS[] = {
    {"sendanimation", Media::Animation}, {"sendaudio", Media::Audio},
    {"senddocument", Media::Document},   {"sendlivephoto", Media::LivePhoto},
    {"sendphoto", Media::Photo},         {"sendvideo", Media::Video},
    {"sendvoice", Media::Voice},         {"sendpaidmedia", Media::PaidMedia},
    {"sendwidget", Media::Widget},       {"sendsharedwidget", Media::SharedWidget}};

enum class Path {
  SendMessage,
  EditMessageText,
  EditEphemeralMessageText,
  MediaSend,
  CopyMessage,
  EditMessageCaption,
  EditEphemeralMessageCaption
};

struct PathName {
  const char *method;
  Path path;
};

// Each method but the media sends under the name the server looks it up by.
const PathName PATHS[] = {{"sendmessage", Path::SendMessage},
                          {"editmessagetext", Path::EditMessageText},
                          {"editephemeralmessagetext", Path::EditEphemeralMessageText},
                          {"copymessage", Path::CopyMessage},
                          {"editmessagecaption", Path::EditMessageCaption},
                          {"editephemeralmessagecaption", Path::EditEphemeralMessageCaption}};

[[noreturn]] void fail(std::size_t request, const char *message) {
  std::fprintf(stderr, "reference: request %zu %s\n", request, message);
  std::fflush(stderr);
  std::_Exit(2);
}

// Yields, so the run_main that runs the event ending a wait returns without
// polling, where it would poll until TDLib's next timer or for its whole
// timeout (tdactor/td/actor/impl/Scheduler.cpp, Scheduler::run_no_guard()).
void end_wait(bool &flag) {
  flag = true;
  td::Scheduler::instance()->yield();
}

struct TdState {
  bool parameters_set = false;
};

class Callback final : public td::TdCallback {
 public:
  explicit Callback(TdState *state) : state_(state) {
  }

  void on_result(std::uint64_t id, td_api::object_ptr<td_api::Object> result) final {
    if (id == SET_PARAMETERS_ID) {
      end_wait(state_->parameters_set);
    }
  }

  void on_error(std::uint64_t id, td_api::object_ptr<td_api::error> error) final {
    std::fprintf(stderr, "reference: TDLib's request %llu failed: %d %s\n",
                 static_cast<unsigned long long>(id), error->code_, error->message_.c_str());
    std::fflush(stderr);
    std::_Exit(1);
  }

 private:
  TdState *state_;
};

// The query the server builds once its HTTP layer has decoded the request,
// the field and its entities under the names its method reads them by.
PromisedQueryPtr make_query(td::Slice method, td::Slice field_name, td::Slice entities_name,
                            td::Slice field, td::Slice parse_mode, td::Slice entities,
                            td::unique_ptr<Query> &answered) {
  td::vector<td::BufferSlice> container;
  container.emplace_back(method);
  container.emplace_back(field_name);
  container.emplace_back(field);
  container.emplace_back(td::Slice("parse_mode"));
  container.emplace_back(parse_mode);
  container.emplace_back(entities_name);
  container.emplace_back(entities);
  auto method_slice = container[0].as_mutable_slice();
  td::vector<std::pair<td::MutableSlice, td::MutableSlice>> args;
  args.emplace_back(container[1].as_mutable_slice(), container[2].as_mutable_slice());
  args.emplace_back(container[3].as_mutable_slice(), container[4].as_mutable_slice());
  args.emplace_back(container[5].as_mutable_slice(), container[6].as_mutable_slice());
  auto promise = td::PromiseCreator::lambda([&answered](td::Result<td::unique_ptr<Query>> r_query) {
    if (r_query.is_ok()) {
      answered = r_query.move_as_ok();
    }
  });
  auto query = td::make_unique<Query>(std::move(container), td::Slice(), false, method_slice,
                                      std::move(args),
                                      td::vector<std::pair<td::MutableSlice, td::MutableSlice>>(),
                                      td::vector<td::HttpFile>(), nullptr, td::IPAddress(), false);
  return PromisedQueryPtr(query.release(), PromiseDeleter(std::move(promise)));
}

td::string refused(td::unique_ptr<Query> &answered) {
  CHECK(answered != nullptr);
  auto line = answered->answer().as_slice().str();
  answered = nullptr;
  return line;
}

// TDLib passes its error on as its object (td/telegram/Td.cpp,
// Td::send_error()), which the server's callback reports.
td::string refused_by_td(PromisedQueryPtr query, td::Status status,
                         td::unique_ptr<Query> &answered) {
  get(FailQueryWithTdError())(
      std::move(query), td_api::make_object<td_api::error>(status.code(), status.message().str()),
      td::CSlice());
  return refused(answered);
}

td::string accepted(std::size_t request, const td_api::formattedText &text) {
  for (auto &entity : text.entities_) {
    // The server writes a text mention with the user it knows, which a
    // later reference gives.
    if (entity->type_->get_id() == td_api::textEntityTypeMentionName::ID) {
      fail(request, "reads back a text mention, which the reference does not cover yet");
    }
  }
  return td::json_encode<td::string>(td::json_object([&text](auto &object) {
    object("ok", td::JsonTrue());
    object("text", text.text_);
    write_entities(WriteEntities(), object, text.entities_);
  }));
}

// Telegram's servers echo what the encoding sends, a mention by ID returning
// in its message form.
td::vector<td::tl_object_ptr<telegram_api::MessageEntity>> echo(
    td::vector<td::tl_object_ptr<telegram_api::MessageEntity>> &&entities) {
  for (auto &entity : entities) {
    if (entity->get_id() == telegram_api::inputMessageEntityMentionName::ID) {
      auto input = td::move_tl_object_as<telegram_api::inputMessageEntityMentionName>(entity);
      auto user_id = BOT_USER_ID;
      if (input->user_id_->get_id() != telegram_api::inputUserSelf::ID) {
        CHECK(input->user_id_->get_id() == telegram_api::inputUser::ID);
        user_id = static_cast<const telegram_api::inputUser *>(input->user_id_.get())->user_id_;
      }
      entity = td::make_tl_object<telegram_api::messageEntityMentionName>(input->offset_,
                                                                          input->length_, user_id);
    }
  }
  return std::move(entities);
}

// The content each media send's handler builds around its caption, each other
// argument valid (telegram-bot-api/Client.cpp,
//     Client::process_send_animation_query(),
//     Client::process_send_audio_query(),
//     Client::process_send_document_query(),
//     Client::process_send_live_photo_query(),
//     Client::process_send_photo_query(),
//     Client::process_send_video_query(),
//     Client::process_send_voice_query(),
//     Client::process_send_paid_media_query(),
//     Client::process_send_widget_query(),
//     Client::process_send_shared_widget_query()).
td_api::object_ptr<td_api::InputMessageContent> make_input_content(
    Media media, td_api::object_ptr<td_api::formattedText> caption) {
  auto file = [] {
    return td_api::make_object<td_api::inputFileRemote>(FILE_URL);
  };
  switch (media) {
    case Media::Animation:
      return td_api::make_object<td_api::inputMessageAnimation>(
          td_api::make_object<td_api::inputAnimation>(file(), nullptr, td::vector<td::int32>(), 0,
                                                      0, 0),
          std::move(caption), false, false);
    case Media::Audio:
      return td_api::make_object<td_api::inputMessageAudio>(
          td_api::make_object<td_api::inputAudio>(file(), nullptr, 0, td::string(), td::string()),
          std::move(caption));
    case Media::Document:
      return td_api::make_object<td_api::inputMessageDocument>(
          td_api::make_object<td_api::inputDocument>(file(), nullptr, false), std::move(caption));
    case Media::LivePhoto:
      return td_api::make_object<td_api::inputMessagePhoto>(
          td_api::make_object<td_api::inputPhoto>(
              file(), nullptr, td_api::make_object<td_api::inputFileRemote>(LIVE_PHOTO_URL),
              td::vector<td::int32>(), 0, 0),
          std::move(caption), false, nullptr, false);
    case Media::Photo:
      return td_api::make_object<td_api::inputMessagePhoto>(
          td_api::make_object<td_api::inputPhoto>(file(), nullptr, nullptr, td::vector<td::int32>(),
                                                  0, 0),
          std::move(caption), false, nullptr, false);
    case Media::Video:
      return td_api::make_object<td_api::inputMessageVideo>(
          td_api::make_object<td_api::inputVideo>(file(), nullptr, nullptr, 0,
                                                  td::vector<td::int32>(), 0, 0, 0, false),
          std::move(caption), false, nullptr, false);
    case Media::Voice:
      return td_api::make_object<td_api::inputMessageVoiceNote>(
          td_api::make_object<td_api::inputVoiceNote>(file(), 0, td::string()), std::move(caption),
          nullptr);
    case Media::PaidMedia: {
      td::vector<td_api::object_ptr<td_api::inputPaidMedia>> paid_media;
      paid_media.push_back(td_api::make_object<td_api::inputPaidMedia>(
          td_api::make_object<td_api::inputPaidMediaTypePhoto>(nullptr), file(), nullptr,
          td::vector<td::int32>(), 0, 0));
      return td_api::make_object<td_api::inputMessagePaidMedia>(
          1, std::move(paid_media), std::move(caption), false, td::string());
    }
    case Media::Widget:
      return td_api::make_object<td_api::inputMessageWidget>(
          100, 100, "<p>widget</p>", td::string(), td::string(), std::move(caption), false, false,
          false);
    case Media::SharedWidget:
      return td_api::make_object<td_api::inputMessageSharedWidget>(7, td::string(),
                                                                   std::move(caption), false);
  }
  UNREACHABLE();
  return nullptr;
}

telegram_api::object_ptr<telegram_api::Photo> make_photo(td::int64 id) {
  auto photo = telegram_api::make_object<telegram_api::photo>();
  photo->id_ = id;
  photo->access_hash_ = 1;
  photo->file_reference_ = td::BufferSlice(td::Slice("ref"));
  photo->date_ = 1700000000;
  photo->sizes_.push_back(telegram_api::make_object<telegram_api::photoSize>("x", 800, 600, 50000));
  photo->dc_id_ = 2;
  return std::move(photo);
}

telegram_api::object_ptr<telegram_api::Document> make_document(
    td::int64 id, td::string mime_type,
    td::vector<telegram_api::object_ptr<telegram_api::DocumentAttribute>> attributes) {
  auto document = telegram_api::make_object<telegram_api::document>();
  document->id_ = id;
  document->access_hash_ = 1;
  document->file_reference_ = td::BufferSlice(td::Slice("ref"));
  document->date_ = 1700000000;
  document->mime_type_ = std::move(mime_type);
  document->size_ = 100000;
  document->dc_id_ = 2;
  document->attributes_ = std::move(attributes);
  return std::move(document);
}

telegram_api::object_ptr<telegram_api::DocumentAttribute> video_attribute() {
  auto video = telegram_api::make_object<telegram_api::documentAttributeVideo>();
  video->duration_ = 1.0;
  video->w_ = 100;
  video->h_ = 100;
  return std::move(video);
}

telegram_api::object_ptr<telegram_api::DocumentAttribute> audio_attribute(bool voice) {
  auto audio = telegram_api::make_object<telegram_api::documentAttributeAudio>();
  audio->voice_ = voice;
  audio->duration_ = 1;
  return std::move(audio);
}

telegram_api::object_ptr<telegram_api::MessageMedia> make_media_document(
    td::int64 id, td::string mime_type,
    td::vector<telegram_api::object_ptr<telegram_api::DocumentAttribute>> attributes, bool video,
    bool voice) {
  auto media = telegram_api::make_object<telegram_api::messageMediaDocument>();
  media->document_ = make_document(id, std::move(mime_type), std::move(attributes));
  media->video_ = video;
  media->voice_ = voice;
  return std::move(media);
}

telegram_api::object_ptr<telegram_api::MessageMedia> make_media_photo(td::int64 id) {
  auto media = telegram_api::make_object<telegram_api::messageMediaPhoto>();
  media->photo_ = make_photo(id);
  return std::move(media);
}

// The media Telegram's servers return with each media send's message, of the
// kind the send's content takes.
telegram_api::object_ptr<telegram_api::MessageMedia> make_media(Media media) {
  td::vector<telegram_api::object_ptr<telegram_api::DocumentAttribute>> attributes;
  switch (media) {
    case Media::Animation:
      attributes.push_back(telegram_api::make_object<telegram_api::documentAttributeAnimated>());
      attributes.push_back(video_attribute());
      return make_media_document(5004, "video/mp4", std::move(attributes), false, false);
    case Media::Audio:
      attributes.push_back(audio_attribute(false));
      return make_media_document(5005, "audio/mpeg", std::move(attributes), false, false);
    case Media::Document:
      attributes.push_back(
          telegram_api::make_object<telegram_api::documentAttributeFilename>("file.txt"));
      return make_media_document(5006, "text/plain", std::move(attributes), false, false);
    case Media::LivePhoto: {
      auto photo = telegram_api::make_object<telegram_api::messageMediaPhoto>();
      photo->photo_ = make_photo(5002);
      photo->live_photo_ = true;
      attributes.push_back(video_attribute());
      photo->video_ = make_document(5003, "video/mp4", std::move(attributes));
      return std::move(photo);
    }
    case Media::Photo:
      return make_media_photo(5001);
    case Media::Video:
      attributes.push_back(video_attribute());
      return make_media_document(5007, "video/mp4", std::move(attributes), true, false);
    case Media::Voice:
      attributes.push_back(audio_attribute(true));
      return make_media_document(5008, "audio/ogg", std::move(attributes), false, true);
    case Media::PaidMedia: {
      td::vector<telegram_api::object_ptr<telegram_api::MessageExtendedMedia>> extended_media;
      extended_media.push_back(
          telegram_api::make_object<telegram_api::messageExtendedMedia>(make_media_photo(5001)));
      return telegram_api::make_object<telegram_api::messageMediaPaidMedia>(
          1, std::move(extended_media));
    }
    case Media::Widget:
    case Media::SharedWidget: {
      auto widget = telegram_api::make_object<telegram_api::messageMediaWidget>();
      widget->width_ = 100;
      widget->height_ = 100;
      widget->payload_ = td::gzencode(td::Slice("<p>widget</p>"), 0.9);
      if (media == Media::SharedWidget) {
        widget->flags_ |= telegram_api::messageMediaWidget::WIDGET_ID_MASK;
        widget->widget_id_ = 7;
      }
      return std::move(widget);
    }
  }
  UNREACHABLE();
  return nullptr;
}

const td_api::formattedText *text_of(const td_api::MessageContent *object) {
  switch (object->get_id()) {
    case td_api::messageText::ID:
      return static_cast<const td_api::messageText *>(object)->text_.get();
    case td_api::messageAnimation::ID:
      return static_cast<const td_api::messageAnimation *>(object)->caption_.get();
    case td_api::messageAudio::ID:
      return static_cast<const td_api::messageAudio *>(object)->caption_.get();
    case td_api::messageDocument::ID:
      return static_cast<const td_api::messageDocument *>(object)->caption_.get();
    case td_api::messagePaidMedia::ID:
      return static_cast<const td_api::messagePaidMedia *>(object)->caption_.get();
    case td_api::messagePhoto::ID:
      return static_cast<const td_api::messagePhoto *>(object)->caption_.get();
    case td_api::messageVideo::ID:
      return static_cast<const td_api::messageVideo *>(object)->caption_.get();
    case td_api::messageVoiceNote::ID:
      return static_cast<const td_api::messageVoiceNote *>(object)->caption_.get();
    case td_api::messageWidget::ID:
      return static_cast<const td_api::messageWidget *>(object)->caption_.get();
    default:
      return nullptr;
  }
}

// Telegram's servers return the message whole, which TDLib reads back
// (td/telegram/MessagesManager.cpp,
//     MessagesManager::parse_telegram_api_message(),
//     MessagesManager::parse_ephemeral_message()), and the server writes its
// content's text or caption as MessagesManager gives it for the bot's own
// message (td/telegram/MessagesManager.cpp,
//     MessagesManager::get_message_message_content_object();
// telegram-bot-api/Client.cpp, Client::JsonMessage::store()).
td::string read_back_message(std::size_t request, td::Td *td, bool is_ephemeral, td::string text,
                             td::vector<td::tl_object_ptr<telegram_api::MessageEntity>> &&entities,
                             telegram_api::object_ptr<telegram_api::MessageMedia> media) {
  auto dialog_id = td::DialogId(td::UserId(CHAT_USER_ID));
  auto date = td::G()->unix_time();
  td::unique_ptr<td::MessageContent> content;
  td::MessageId message_id;
  if (is_ephemeral) {
    auto message = telegram_api::make_object<telegram_api::ephemeralMessage>();
    message->out_ = true;
    message->id_ = 1;
    message->from_id_ = telegram_api::make_object<telegram_api::peerUser>(BOT_USER_ID);
    message->peer_id_ = telegram_api::make_object<telegram_api::peerUser>(CHAT_USER_ID);
    message->receiver_id_ = CHAT_USER_ID;
    message->date_ = date;
    message->message_ = std::move(text);
    message->entities_ = std::move(entities);
    message->media_ = std::move(media);
    content = get_deduced(ParseEphemeralMessage())(td, std::move(message), "reference").content;
  } else {
    auto message = telegram_api::make_object<telegram_api::message>();
    message->out_ = true;
    message->id_ = 1;
    message->from_id_ = telegram_api::make_object<telegram_api::peerUser>(BOT_USER_ID);
    message->peer_id_ = telegram_api::make_object<telegram_api::peerUser>(CHAT_USER_ID);
    message->date_ = date;
    message->message_ = std::move(text);
    message->entities_ = std::move(entities);
    message->media_ = std::move(media);
    auto info =
        get_deduced(ParseTelegramApiMessage())(td, std::move(message), false, false, "reference");
    content = std::move(info.content);
    message_id = info.message_id;
  }
  CHECK(content != nullptr);

  auto object =
      td::get_message_content_object(content.get(), td, dialog_id, message_id, dialog_id, true,
                                     true, false, td::DialogId(td::UserId(BOT_USER_ID)), date, date,
                                     false, false, -1, false, false, "reference");
  const auto *read_back = object == nullptr ? nullptr : text_of(object.get());
  if (read_back == nullptr) {
    fail(request, "reads back a content without a text or a caption");
  }
  return accepted(request, *read_back);
}

td::string check_text_in_td(std::size_t request, td::Td *td, PromisedQueryPtr query,
                            td_api::object_ptr<td_api::inputMessageText> input_message_text,
                            td::unique_ptr<Query> &answered) {
  auto dialog_id = td::DialogId(td::UserId(CHAT_USER_ID));

  // MessagesManager::send_message reads the content through this, and a
  // text's copy for sending keeps it whole
  // (td/telegram/MessagesManager.cpp,
  //     MessagesManager::process_input_message_content();
  // td/telegram/MessageContent.cpp, dup_message_content()).
  bool is_premium = td->option_manager_->get_option_boolean("is_premium");
  auto r_content = td::get_input_message_content(
      dialog_id, td_api::object_ptr<td_api::InputMessageContent>(std::move(input_message_text)), td,
      is_premium);
  if (r_content.is_error()) {
    return refused_by_td(std::move(query), r_content.move_as_error(), answered);
  }
  auto content = r_content.move_as_ok();
  const auto *text = td::get_message_content_text(content.content.get());
  CHECK(text != nullptr);

  // The encoding of the text's entities, through the overload that forwards
  // to the one the send query calls (td/telegram/MessagesManager.cpp,
  // SendMessageQuery::send()).
  auto input_entities =
      td::get_input_message_entities(td->user_manager_.get(), text, "SendMessageQuery");

  // The read-back skips new entities, and media timestamps for a bot
  // (td/telegram/MessagesManager.cpp,
  //     MessagesManager::on_update_sent_text_message()).
  auto read_back = td::get_message_text(
      td->user_manager_.get(), text->text, echo(std::move(input_entities)), true,
      td->auth_manager_->is_bot(), td::G()->unix_time(), false, "on_update_sent_text_message");

  // A bot never skips bot commands, its messages' media timestamp bound
  // stays -1, and a server message passes the user manager
  // (td/telegram/MessagesManager.cpp,
  //     MessagesManager::need_skip_bot_commands(),
  //     MessagesManager::get_message_max_media_timestamp();
  // td/telegram/MessageContent.cpp, get_message_content_object()).
  auto object = td::get_formatted_text_object(td->user_manager_.get(), read_back, false, -1);
  return accepted(request, *object);
}

td::string check_caption_in_td(std::size_t request, td::Td *td, Media media, PromisedQueryPtr query,
                               td_api::object_ptr<td_api::formattedText> caption,
                               td::unique_ptr<Query> &answered) {
  auto dialog_id = td::DialogId(td::UserId(CHAT_USER_ID));

  // MessagesManager::send_message reads the content through this, then sends
  // its copy (td/telegram/MessagesManager.cpp,
  //     MessagesManager::process_input_message_content(),
  //     MessagesManager::send_message()).
  bool is_premium = td->option_manager_->get_option_boolean("is_premium");
  auto r_content = td::get_input_message_content(
      dialog_id, make_input_content(media, std::move(caption)), td, is_premium);
  if (r_content.is_error()) {
    return refused_by_td(std::move(query), r_content.move_as_error(), answered);
  }
  auto content =
      td::dup_message_content(td, dialog_id, r_content.ok().content.get(),
                              td::MessageContentDupType::Send, false, td::MessageCopyOptions());
  CHECK(content != nullptr);
  const auto *text = td::get_message_content_text(content.get());
  CHECK(text != nullptr);

  // The encoding of the caption's entities (td/telegram/MessagesManager.cpp,
  // SendMediaQuery::send()).
  auto input_entities =
      td::get_input_message_entities(td->user_manager_.get(), text, "SendMediaQuery");
  return read_back_message(request, td, false, text->text, echo(std::move(input_entities)),
                           make_media(media));
}

// The lines MessagesManager::edit_message_text and
// MessageQueryManager::edit_ephemeral_message run once their checks of the
// message pass, and the encoding of their queries
// (td/telegram/MessagesManager.cpp, MessagesManager::edit_message_text(),
//     EditMessageQuery::send();
// td/telegram/MessageQueryManager.cpp,
//     MessageQueryManager::edit_ephemeral_message(),
//     EditEphemeralMessageQuery::send()).
td::string check_text_edit_in_td(std::size_t request, td::Td *td, bool is_ephemeral,
                                 PromisedQueryPtr query,
                                 td_api::object_ptr<td_api::inputMessageText> input_message_text,
                                 td::unique_ptr<Query> &answered) {
  auto dialog_id = td::DialogId(td::UserId(CHAT_USER_ID));
  auto r_input_message_text = td::process_input_message_text(
      td, dialog_id, td_api::object_ptr<td_api::InputMessageContent>(std::move(input_message_text)),
      td->auth_manager_->is_bot());
  if (r_input_message_text.is_error()) {
    return refused_by_td(std::move(query), r_input_message_text.move_as_error(), answered);
  }
  auto text = std::move(r_input_message_text.ok_ref().text);
  auto input_entities = td::get_input_message_entities(
      td->user_manager_.get(), &text,
      is_ephemeral ? "EditEphemeralMessageQuery" : "EditMessageQuery");

  // Telegram's servers return an edited text with a link preview at most,
  // which keeps the text (td/telegram/MessageContent.cpp,
  // get_message_content()).
  return read_back_message(request, td, is_ephemeral, std::move(text.text),
                           echo(std::move(input_entities)), nullptr);
}

// The lines MessagesManager::edit_message_caption and
// MessageQueryManager::edit_ephemeral_message_caption run once their checks of
// the message pass, and the encoding of their queries
// (td/telegram/MessagesManager.cpp, MessagesManager::edit_message_caption(),
//     EditMessageQuery::send();
// td/telegram/MessageQueryManager.cpp,
//     MessageQueryManager::edit_ephemeral_message_caption(),
//     EditEphemeralMessageQuery::send()).
td::string check_caption_edit_in_td(std::size_t request, td::Td *td, bool is_ephemeral,
                                    PromisedQueryPtr query,
                                    td_api::object_ptr<td_api::formattedText> caption,
                                    td::unique_ptr<Query> &answered) {
  auto dialog_id = td::DialogId(td::UserId(CHAT_USER_ID));
  auto r_caption = td::get_formatted_text(td, dialog_id, std::move(caption),
                                          td->auth_manager_->is_bot(), true, false, false);
  if (r_caption.is_error()) {
    return refused_by_td(std::move(query), r_caption.move_as_error(), answered);
  }
  auto text = r_caption.move_as_ok();
  auto input_entities = td::get_input_message_entities(
      td->user_manager_.get(), &text,
      is_ephemeral ? "EditEphemeralMessageQuery" : "EditMessageQuery");

  // The edited message holds a photo, as Verdigram's check takes it to.
  return read_back_message(request, td, is_ephemeral, std::move(text.text),
                           echo(std::move(input_entities)), make_media(Media::Photo));
}

td::string check_copy_in_td(std::size_t request, td::Td *td, PromisedQueryPtr query,
                            bool replace_caption, td_api::object_ptr<td_api::formattedText> caption,
                            td::unique_ptr<Query> &answered) {
  auto dialog_id = td::DialogId(td::UserId(CHAT_USER_ID));

  // MessagesManager::send_message reads the options the server's handler
  // builds, each other argument at its default
  // (telegram-bot-api/Client.cpp, Client::process_copy_message_query();
  // td/telegram/MessagesManager.cpp, MessagesManager::send_message()).
  auto r_copy_options = td::MessageCopyOptions::get_message_copy_options(
      td, dialog_id,
      td_api::make_object<td_api::messageCopyOptions>(true, replace_caption, std::move(caption),
                                                      false));
  if (r_copy_options.is_error()) {
    return refused_by_td(std::move(query), r_copy_options.move_as_error(), answered);
  }
  auto copy_options = r_copy_options.move_as_ok();

  // TDLib copies a message with a new caption itself, and leaves any other
  // copy to Telegram's servers (td/telegram/MessagesManager.cpp,
  // MessagesManager::get_forwarded_messages()). The copied message holds a
  // photo without a caption, as Verdigram's check takes it to.
  bool is_local_copy = !copy_options.is_supported_server_side(td, td::MessageTopic());
  auto copied = td::get_message_content(td, td::FormattedText(), nullptr, make_media(Media::Photo),
                                        dialog_id, td::G()->unix_time(), true, td::UserId(),
                                        nullptr, nullptr, "reference");
  auto content = td::dup_message_content(
      td, dialog_id, copied.get(),
      is_local_copy ? td::MessageContentDupType::Copy : td::MessageContentDupType::ServerCopy,
      false, std::move(copy_options));
  CHECK(content != nullptr);
  const auto *text = td::get_message_content_text(content.get());
  CHECK(text != nullptr);

  // A server copy goes as a forward, which sends no caption
  // (td/telegram/MessagesManager.cpp, MessagesManager::do_forward_messages()),
  // and a local copy is sent with its caption (td/telegram/MessagesManager.cpp,
  // SendMediaQuery::send()).
  if (!is_local_copy) {
    return read_back_message(request, td, false, td::string(),
                             td::vector<td::tl_object_ptr<telegram_api::MessageEntity>>(),
                             make_media(Media::Photo));
  }
  auto input_entities =
      td::get_input_message_entities(td->user_manager_.get(), text, "SendMediaQuery");
  return read_back_message(request, td, false, text->text, echo(std::move(input_entities)),
                           make_media(Media::Photo));
}

td::string check(std::size_t request, td::ConcurrentScheduler &scheduler,
                 td::ActorOwn<td::Td> &td_actor, td::Slice method, td::Slice field,
                 td::Slice parse_mode, td::Slice entities) {
  // The query lowercases the method's name, which the server looks up
  // (telegram-bot-api/Query.cpp, Query::Query();
  // telegram-bot-api/Client.cpp, Client::on_cmd()).
  auto name = td::to_lower(method);
  auto path = Path::MediaSend;
  const MediaSend *media_send = nullptr;
  for (const auto &send : MEDIA_SENDS) {
    if (name == send.method) {
      media_send = &send;
    }
  }
  if (media_send == nullptr) {
    const PathName *path_name = nullptr;
    for (const auto &other : PATHS) {
      if (name == other.method) {
        path_name = &other;
      }
    }
    if (path_name == nullptr) {
      fail(request, "names a method the reference does not cover yet");
    }
    path = path_name->path;
  }
  bool reads_text = path == Path::SendMessage || path == Path::EditMessageText ||
                    path == Path::EditEphemeralMessageText;
  bool is_ephemeral =
      path == Path::EditEphemeralMessageText || path == Path::EditEphemeralMessageCaption;

  td::unique_ptr<Query> answered;
  auto query = reads_text
                   ? make_query(method, "text", "entities", field, parse_mode, entities, answered)
                   : make_query(method, "caption", "caption_entities", field, parse_mode, entities,
                                answered);

  // Each handler reads the field through one of these, and Client::on_cmd
  // reports its Status (telegram-bot-api/Client.cpp,
  // Client::get_input_message_text(), Client::get_caption()); a copy reads a
  // caption only where the request carries one
  // (telegram-bot-api/Client.cpp, Client::process_copy_message_query()).
  td_api::object_ptr<td_api::inputMessageText> input_message_text;
  td_api::object_ptr<td_api::formattedText> caption;
  bool replace_caption = path != Path::CopyMessage || query->has_arg("caption");
  td::Status status;
  if (reads_text) {
    auto r_input_message_text = get(GetInputMessageText())(query.get());
    if (r_input_message_text.is_error()) {
      status = r_input_message_text.move_as_error();
    } else {
      input_message_text = r_input_message_text.move_as_ok();
    }
  } else if (replace_caption) {
    auto r_caption = get(GetCaption())(query.get());
    if (r_caption.is_error()) {
      status = r_caption.move_as_error();
    } else {
      caption = r_caption.move_as_ok();
    }
  }
  if (status.is_error()) {
    get(FailQueryWithError())(std::move(query), status.code(), status.message(), td::CSlice());
    return refused(answered);
  }

  // TDLib's functions read G(), the Global of the actor whose event runs them.
  td::string line;
  bool done = false;
  {
    auto guard = scheduler.get_main_guard();
    td::send_lambda(td_actor.get(), [&] {
      auto *td = td_actor.get().get_actor_unsafe();
      switch (path) {
        case Path::SendMessage:
          line = check_text_in_td(request, td, std::move(query), std::move(input_message_text),
                                  answered);
          break;
        case Path::EditMessageText:
        case Path::EditEphemeralMessageText:
          line = check_text_edit_in_td(request, td, is_ephemeral, std::move(query),
                                       std::move(input_message_text), answered);
          break;
        case Path::MediaSend:
          line = check_caption_in_td(request, td, media_send->media, std::move(query),
                                     std::move(caption), answered);
          break;
        case Path::CopyMessage:
          line = check_copy_in_td(request, td, std::move(query), replace_caption,
                                  std::move(caption), answered);
          break;
        case Path::EditMessageCaption:
        case Path::EditEphemeralMessageCaption:
          line = check_caption_edit_in_td(request, td, is_ephemeral, std::move(query),
                                          std::move(caption), answered);
          break;
      }
      end_wait(done);
    });
  }
  while (!done) {
    scheduler.run_main(10);
  }
  return line;
}

int run(int argc, char **argv) {
  SET_VERBOSITY_LEVEL(VERBOSITY_NAME(ERROR));
  if (argc != 2) {
    std::fprintf(stderr, "usage: reference <database folder>\n");
    return 2;
  }

  td::ConcurrentScheduler scheduler(0, 0);
  scheduler.start();
  td::Td::Options options;
  options.net_query_stats = std::make_shared<td::NetQueryStats>();
  TdState state;
  auto td_actor = scheduler.create_actor_unsafe<td::Td>(0, "Td", td::make_unique<Callback>(&state),
                                                        std::move(options));
  {
    auto guard = scheduler.get_main_guard();
    std::uint64_t id = SET_PARAMETERS_ID;
    auto request = [&](td_api::object_ptr<td_api::Function> function) {
      td::send_closure_later(td_actor, &td::Td::request, ++id, std::move(function));
    };

    // Queued before the parameters, so TDLib applies it right after it
    // creates its connections' actor (td/telegram/Td.cpp,
    // Td::init_options_and_network()).
    request(td_api::make_object<td_api::setNetworkType>(
        td_api::make_object<td_api::networkTypeNone>()));
    for (auto option : SERVER_OPTIONS) {
      request(td_api::make_object<td_api::setOption>(
          option, td_api::make_object<td_api::optionValueBoolean>(true)));
    }

    // The server's parameters, but for its folders and its credentials, which
    // no request ever sends (telegram-bot-api/Client.cpp,
    // Client::on_update_authorization_state()).
    auto parameters = td_api::make_object<td_api::setTdlibParameters>();
    parameters->database_directory_ = argv[1];
    parameters->api_id_ = 1;
    parameters->api_hash_ = "00000000000000000000000000000000";
    parameters->system_language_code_ = "en";
    parameters->device_model_ = "server";
    parameters->application_version_ = "reference";
    td::send_closure_later(td_actor, &td::Td::request, SET_PARAMETERS_ID,
                           td_api::object_ptr<td_api::Function>(std::move(parameters)));
  }
  while (!state.parameters_set) {
    scheduler.run_main(10);
  }

  bool logged_in = false;
  {
    auto guard = scheduler.get_main_guard();
    td::send_lambda(td_actor.get(), [&] {
      auto *td = td_actor.get().get_actor_unsafe();
      td->auth_manager_.get()->*get(AuthManagerIsBot()) = true;
      td->auth_manager_.get()->*get_deduced(AuthManagerState()) = get_deduced(AuthManagerStateOk());
      (td->user_manager_.get()->*get(UserManagerSetMyId()))(td::UserId(BOT_USER_ID));
      end_wait(logged_in);
    });
  }
  while (!logged_in) {
    scheduler.run_main(10);
  }

  std::string line;
  std::size_t request = 0;
  while (std::getline(std::cin, line)) {
    request++;
    auto tab = line.find('\t');
    auto second_tab = tab == std::string::npos ? tab : line.find('\t', tab + 1);
    auto third_tab = second_tab == std::string::npos ? second_tab : line.find('\t', second_tab + 1);
    if (third_tab == std::string::npos) {
      fail(request, "holds fewer than three tabs");
    }
    auto r_field = td::hex_decode(td::Slice(line).substr(tab + 1, second_tab - tab - 1));
    if (r_field.is_error()) {
      fail(request, "holds a field that is no hex");
    }
    auto r_parse_mode =
        td::hex_decode(td::Slice(line).substr(second_tab + 1, third_tab - second_tab - 1));
    if (r_parse_mode.is_error()) {
      fail(request, "holds a parse mode that is no hex");
    }
    auto r_entities = td::hex_decode(td::Slice(line).substr(third_tab + 1));
    if (r_entities.is_error()) {
      fail(request, "holds entities that are no hex");
    }
    auto answer = check(request, scheduler, td_actor, td::Slice(line).substr(0, tab), r_field.ok(),
                        r_parse_mode.ok(), r_entities.ok());
    std::fwrite(answer.data(), 1, answer.size(), stdout);
    std::fputc('\n', stdout);
    std::fflush(stdout);
  }

  // Skips Td's shutdown, which a run that answered has no use for.
  std::_Exit(0);
}

}  // namespace reference

int main(int argc, char **argv) {
  return reference::run(argc, argv);
}
