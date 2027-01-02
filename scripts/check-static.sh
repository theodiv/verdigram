#!/usr/bin/env bash
#
# Fails where an ELF program names an interpreter or a shared library, or a
# Windows program imports a DLL of the C runtime.
set -euo pipefail
cd "$(dirname "$0")/.."

if (( $# != 1 )); then
  printf "Usage: scripts/check-static.sh <program>\n" >&2
  exit 2
fi
program=$1
if [[ $program == *[![:print:]]* ]]; then
  printf "Error: The program's path holds a character that is not printable\n" >&2
  exit 1
fi
if [[ ! -f $program ]]; then
  printf "Error: The program %s is missing\n" "$program" >&2
  exit 1
fi

host=$(rustc --print host-tuple)
sysroot=$(rustc --print sysroot)
if command -v cygpath > /dev/null; then
  sysroot=$(cygpath --unix "$sysroot")
fi

readobj=$sysroot/lib/rustlib/$host/bin/llvm-readobj
if [[ -f $readobj.exe ]]; then
  readobj=$readobj.exe
fi
if [[ ! -f $readobj ]]; then
  printf "Error: The toolchain lacks llvm-readobj, which llvm-tools holds\n" >&2
  exit 1
fi

# Reads the program, each line without the carriage return Windows ends it with.
read_program() {
  "$readobj" "$@" "$program" | tr -d '\r'
}

print_libraries() {
  local library
  while IFS= read -r library; do
    printf "library: %s\n" "$library"
  done <<< "${1:-none}"
}

format=$(read_program --file-headers | sed -n 's/^Format: //p')
case $format in
  elf*)
    interpreter=$(read_program --elf-output-style=GNU --program-headers |
      sed -n 's/.*\[Requesting program interpreter: \(.*\)\]$/\1/p')
    libraries=$(read_program --needed-libs | sed -n '/^NeededLibraries \[/,/^\]/s/^  *\([^ ].*\)$/\1/p')
    printf "interpreter: %s\n" "${interpreter:-none}"
    print_libraries "$libraries"
    if [[ -n $interpreter || -n $libraries ]]; then
      printf "Error: The program names an interpreter or a shared library\n" >&2
      exit 1
    fi
    ;;
  COFF*)
    libraries=$(read_program --coff-imports | sed -n 's/^ *Name: \(.*\.dll\)$/\1/Ip')
    if [[ -z $libraries ]]; then
      printf "Error: llvm-readobj lists no DLL that the program imports\n" >&2
      exit 1
    fi
    print_libraries "$libraries"
    if grep -Eiq '^(vcruntime|msvcp|api-ms-win-crt-|ucrtbase)' <<< "$libraries"; then
      printf "Error: The program imports a DLL of the C runtime\n" >&2
      exit 1
    fi
    ;;
  *)
    printf "Error: The program is neither an ELF nor a Windows program\n" >&2
    exit 1
    ;;
esac
