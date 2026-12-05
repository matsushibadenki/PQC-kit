"""16 KiB page checks for arm64 ELF64 libraries and their direct-mapped APK entries."""
from struct import Struct, unpack_from
from zipfile import ZIP_STORED

PAGE_SIZE = 16 * 1024
PROGRAM_HEADER = Struct("<IIQQQQQQ")


def check_load_segments(elf):
    if len(elf) < 64 or elf[:6] != b"\x7fELF\x02\x01" or unpack_from("<H", elf, 18)[0] != 183:
        raise ValueError("expected a little-endian arm64 ELF64 library")
    table = unpack_from("<Q", elf, 32)[0]
    stride, count = unpack_from("<HH", elf, 54)
    if table < 64 or stride != PROGRAM_HEADER.size or table + count * stride > len(elf):
        raise ValueError("invalid ELF64 program header table")

    loads = 0
    for index in range(count):
        kind, _, offset, address, _, _, _, alignment = PROGRAM_HEADER.unpack_from(elf, table + index * stride)
        if kind != 1:  # PT_LOAD
            continue
        loads += 1
        if alignment < PAGE_SIZE or alignment & (alignment - 1):
            raise ValueError(f"PT_LOAD[{index}] has invalid 16 KiB alignment (p_align={alignment})")
        if (address - offset) % alignment:
            raise ValueError(f"PT_LOAD[{index}] file offset and virtual address differ modulo p_align")
    if not loads:
        raise ValueError("ELF contains no PT_LOAD segments")
    return loads


def check_apk_entry(apk_file, entry):
    if entry.compress_type != ZIP_STORED:
        raise ValueError(f"{entry.filename} must be uncompressed for direct mapping")
    # zipalign may add padding only to the local header. ZipInfo.extra is from the central directory.
    apk_file.seek(entry.header_offset)
    header = apk_file.read(30)
    if len(header) != 30 or header[:4] != b"PK\x03\x04":
        raise ValueError("invalid ZIP local file header")
    name_length, extra_length = unpack_from("<HH", header, 26)
    offset = entry.header_offset + len(header) + name_length + extra_length
    if offset % PAGE_SIZE:
        raise ValueError(f"{entry.filename} data offset {offset} is not on a 16 KiB boundary")
    return offset
