#!/usr/bin/env bash
#
# Fails where an ELF program names an interpreter or a shared library, or a
# Windows program imports a DLL of the C runtime.
#
# shellcheck disable=SC1091
set -euo pipefail

source "$(dirname "$0")/helpers/report.sh"

(( $# == 1 )) || usage '<program>'
program=$1
[[ -f $program ]] || fail "The program is missing"

root=$(dirname "$0")/..
sysroot=$(cd "$root" && rustc --print sysroot)
host=$(cd "$root" && rustc --print host-tuple)
if command -v cygpath > /dev/null; then sysroot=$(cygpath --unix "$sysroot"); fi
readobj=$sysroot/lib/rustlib/$host/bin/llvm-readobj
if [[ -f $readobj.exe ]]; then readobj=$readobj.exe; fi
[[ -f $readobj ]] || fail "The pinned toolchain lacks llvm-readobj, which its llvm-tools component holds"

# Reads the program, each line without the carriage return Windows ends it with.
read_program() {
  "$readobj" "$@" "$program" | tr -d '\r'
}

print_libraries() {
  if [[ -z $1 ]]; then
    printf 'library: none\n'
  else
    while IFS= read -r library; do printf 'library: %s\n' "$library"; done <<< "$1"
  fi
}

format=$(read_program --file-headers | sed -n 's/^Format: //p')
case $format in
  elf*)
    interpreter=$(read_program --elf-output-style=GNU --program-headers |
      sed -n 's/.*\[Requesting program interpreter: \(.*\)\]$/\1/p')
    libraries=$(read_program --needed-libs | sed -n '/^NeededLibraries \[/,/^\]/s/^  *\([^ ].*\)$/\1/p')
    printf 'interpreter: %s\n' "${interpreter:-none}"
    print_libraries "$libraries"
    if [[ -n $interpreter || -n $libraries ]]; then
      fail "The program names an interpreter or a shared library, which the lines above list"
    fi
    ;;
  COFF*)
    libraries=$(read_program --coff-imports | sed -n 's/^ *Name: \(.*\.dll\)$/\1/Ip')
    print_libraries "$libraries"
    if grep -Eiq '^(vcruntime|msvcp|api-ms-win-crt-|ucrtbase)' <<< "$libraries"; then
      fail "The program imports a DLL of the C runtime, which the lines above list"
    fi
    ;;
  *)
    fail "The program is neither an ELF nor a Windows program"
    ;;
esac
