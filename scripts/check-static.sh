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
if [[ ! -f $program ]]; then
  printf "Error: The program is missing\n" >&2
  exit 1
fi

host=$(rustc --print host-tuple)
sysroot=$(rustc --print sysroot)
if command -v cygpath > /dev/null; then
  sysroot=$(cygpath --unix "$sysroot")
fi

readobj=$sysroot/lib/rustlib/$host/bin/llvm-readobj
[[ ! -f $readobj.exe ]] || readobj=$readobj.exe
if [[ ! -f $readobj ]]; then
  printf "Error: The pinned toolchain lacks llvm-readobj, which its llvm-tools component holds\n" >&2
  exit 1
fi

# Reads the program, each line without the carriage return Windows ends it with.
read_program() {
  "$readobj" "$@" "$program" | tr -d '\r'
}

print_libraries() {
  if [[ -z $1 ]]; then
    printf "library: none\n"
  else
    while IFS= read -r library; do printf "library: %s\n" "$library"; done <<< "$1"
  fi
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
      printf "Error: The program names an interpreter or a shared library, which the lines above list\n" >&2
      exit 1
    fi
    ;;
  COFF*)
    libraries=$(read_program --coff-imports | sed -n 's/^ *Name: \(.*\.dll\)$/\1/Ip')
    print_libraries "$libraries"
    if grep -Eiq '^(vcruntime|msvcp|api-ms-win-crt-|ucrtbase)' <<< "$libraries"; then
      printf "Error: The program imports a DLL of the C runtime, which the lines above list\n" >&2
      exit 1
    fi
    ;;
  *)
    printf "Error: The program is neither an ELF nor a Windows program\n" >&2
    exit 1
    ;;
esac
