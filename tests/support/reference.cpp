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
#include "td/telegram/MessageContent.h"
#include "td/telegram/MessageEntity.h"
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

#include "td/utils/common.h"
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
using telegram_bot_api::PromisedQueryPtr;
using telegram_bot_api::PromiseDeleter;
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

struct GetInputMessageText {
  using type = td::Result<td_api::object_ptr<td_api::inputMessageText>> (*)(const Query *);
  friend type get(GetInputMessageText);
};
template struct Steal<GetInputMessageText, &Client::get_input_message_text>;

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

// A bot's login needs Telegram's servers, so the driver sets the flag the
// login would, and TDLib's own ID (td/telegram/UserManager.cpp,
// UserManager::on_get_user()).
struct AuthManagerIsBot {
  using type = bool td::AuthManager::*;
  friend type get(AuthManagerIsBot);
};
template struct Steal<AuthManagerIsBot, &td::AuthManager::is_bot_>;
struct UserManagerSetMyId {
  using type = void (td::UserManager::*)(td::UserId);
  friend type get(UserManagerSetMyId);
};
template struct Steal<UserManagerSetMyId, &td::UserManager::set_my_id>;

// A private nested type escapes the same way, named only as a template
// argument: the friend writes the entities with the server's own writer, as
// it writes a sent text's (telegram-bot-api/Client.cpp,
// Client::JsonMessage::store()).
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

// A private chat with a user, the target every request is sent to.
constexpr td::int64 CHAT_USER_ID = 1234567890;

// The bot's own ID, as in Verdigram's check.
constexpr td::int64 BOT_USER_ID = 987654321;

// The options the server sets to true before its parameters
// (telegram-bot-api/Client.cpp, Client::on_update_authorization_state()).
const char *const SERVER_OPTIONS[] = {
    "disable_network_statistics",    "disable_time_adjustment_protection",
    "ignore_file_names",             "ignore_inline_thumbnails",
    "reuse_uploaded_photos_by_hash", "store_all_files_in_files_directory",
    "use_storage_optimizer"};

constexpr std::uint64_t SET_PARAMETERS_ID = 1;

[[noreturn]] void fail(std::size_t request, const char *message) {
  std::fprintf(stderr, "reference: request %zu %s\n", request, message);
  std::fflush(stderr);
  std::_Exit(2);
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
      state_->parameters_set = true;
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

// The query the server builds once its HTTP layer has decoded the request.
PromisedQueryPtr make_query(td::Slice method, td::Slice field, td::Slice parse_mode,
                            td::Slice entities, td::unique_ptr<Query> &answered) {
  td::vector<td::BufferSlice> container;
  container.emplace_back(method);
  container.emplace_back(td::Slice("text"));
  container.emplace_back(field);
  container.emplace_back(td::Slice("parse_mode"));
  container.emplace_back(parse_mode);
  container.emplace_back(td::Slice("entities"));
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
  auto query = td::make_unique<Query>(
      std::move(container), td::Slice(), false, method_slice, std::move(args),
      td::vector<std::pair<td::MutableSlice, td::MutableSlice>>(), td::vector<td::HttpFile>(),
      nullptr, td::IPAddress(), false);
  return PromisedQueryPtr(query.release(), PromiseDeleter(std::move(promise)));
}

td::string refused(td::unique_ptr<Query> &answered) {
  CHECK(answered != nullptr);
  auto line = answered->answer().as_slice().str();
  answered = nullptr;
  return line;
}

td::string accepted(const td_api::formattedText &text) {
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

td::string check_in_td(std::size_t request, td::Td *td, PromisedQueryPtr query,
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
      dialog_id, td_api::object_ptr<td_api::InputMessageContent>(std::move(input_message_text)),
      td, is_premium);
  if (r_content.is_error()) {
    // TDLib passes the error on as its object (td/telegram/Td.cpp,
    // Td::send_error()), which the server's callback reports.
    auto status = r_content.move_as_error();
    get(FailQueryWithTdError())(
        std::move(query), td_api::make_object<td_api::error>(status.code(), status.message().str()),
        td::CSlice());
    return refused(answered);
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
  auto read_back = td::get_message_text(td->user_manager_.get(), text->text,
                                        echo(std::move(input_entities)), true,
                                        td->auth_manager_->is_bot(), td::G()->unix_time(), false,
                                        "on_update_sent_text_message");

  // A bot never skips bot commands, its messages' media timestamp bound
  // stays -1, and a server message passes the user manager
  // (td/telegram/MessagesManager.cpp,
  //     MessagesManager::need_skip_bot_commands(),
  //     MessagesManager::get_message_max_media_timestamp();
  // td/telegram/MessageContent.cpp, get_message_content_object()).
  auto object = td::get_formatted_text_object(td->user_manager_.get(), read_back, false, -1);
  for (auto &entity : object->entities_) {
    // The server writes a text mention with the user it knows, which a
    // later reference gives.
    if (entity->type_->get_id() == td_api::textEntityTypeMentionName::ID) {
      fail(request, "reads back a text mention, which the reference does not cover yet");
    }
  }
  return accepted(*object);
}

td::string check(std::size_t request, td::ConcurrentScheduler &scheduler,
                 td::ActorOwn<td::Td> &td_actor, td::Slice method, td::Slice field,
                 td::Slice parse_mode, td::Slice entities) {
  td::unique_ptr<Query> answered;
  auto query = make_query(method, field, parse_mode, entities, answered);

  // The query lowercases the method's name, which the server looks up
  // (telegram-bot-api/Query.cpp, Query::Query();
  // telegram-bot-api/Client.cpp, Client::on_cmd()).
  if (query->method() != "sendmessage") {
    fail(request, "names a method the reference does not cover yet");
  }

  // The handler reads the field, and Client::on_cmd reports its Status
  // (telegram-bot-api/Client.cpp, Client::process_send_message_query()).
  auto r_input_message_text = get(GetInputMessageText())(query.get());
  if (r_input_message_text.is_error()) {
    auto status = r_input_message_text.move_as_error();
    get(FailQueryWithError())(std::move(query), status.code(), status.message(), td::CSlice());
    return refused(answered);
  }

  // TDLib's functions read G(), the Global of the actor whose event runs them.
  td::string line;
  bool done = false;
  {
    auto guard = scheduler.get_main_guard();
    td::send_lambda(td_actor.get(), [&] {
      line = check_in_td(request, td_actor.get().get_actor_unsafe(), std::move(query),
                         r_input_message_text.move_as_ok(), answered);
      done = true;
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
      (td->user_manager_.get()->*get(UserManagerSetMyId()))(td::UserId(BOT_USER_ID));
      logged_in = true;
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
    auto answer = check(request, scheduler, td_actor, td::Slice(line).substr(0, tab),
                        r_field.ok(), r_parse_mode.ok(), r_entities.ok());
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
