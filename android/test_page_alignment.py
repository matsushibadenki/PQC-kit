import io
import struct
import unittest
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile, ZipInfo

from page_alignment import PAGE_SIZE, check_apk_entry, check_load_segments


def elf_with_segments(segments):
    header = bytearray(64)
    header[:6] = b"\x7fELF\x02\x01"
    struct.pack_into("<H", header, 18, 183)
    struct.pack_into("<Q", header, 32, len(header))
    struct.pack_into("<HH", header, 54, 56, len(segments))
    for kind, offset, address, alignment in segments:
        header.extend(struct.pack("<IIQQQQQQ", kind, 0, offset, address, 0, 0, 0, alignment))
    return header


class PageAlignmentTests(unittest.TestCase):
    def test_every_load_segment_and_congruence(self):
        # Offsets within a page may be nonzero when the address has the same remainder.
        first = (1, 32, PAGE_SIZE + 32, PAGE_SIZE)
        self.assertEqual(check_load_segments(elf_with_segments([first, (4, 0, 0, 4)])), 1)
        for alignment, address in [(4096, 0), (24576, 0), (PAGE_SIZE, 4)]:
            with self.subTest(alignment=alignment, address=address), self.assertRaisesRegex(ValueError, "PT_LOAD"):
                check_load_segments(elf_with_segments([first, (1, 0, address, alignment)]))

    def test_missing_or_truncated_load_table(self):
        with self.assertRaisesRegex(ValueError, "no PT_LOAD"):
            check_load_segments(elf_with_segments([(4, 0, 0, 4)]))
        with self.assertRaisesRegex(ValueError, "header table"):
            check_load_segments(elf_with_segments([(1, 0, 0, PAGE_SIZE)])[:-1])

    def test_apk_uses_local_header_padding_and_requires_stored_data(self):
        for offset, compression, valid in [(PAGE_SIZE, ZIP_STORED, True),
                                           (4096, ZIP_STORED, False),
                                           (PAGE_SIZE, ZIP_DEFLATED, False)]:
            with self.subTest(offset=offset, compression=compression):
                file = io.BytesIO()
                entry = ZipInfo("lib/arm64-v8a/libtest.so")
                entry.compress_type = compression
                padding = offset - 30 - len(entry.filename) - 4
                entry.extra = struct.pack("<HH", 0xcafe, padding) + bytes(padding)
                with ZipFile(file, "w") as archive:
                    archive.writestr(entry, b"native")
                    entry.extra = b""  # Store the padding only in the local file header.
                with ZipFile(file) as archive:
                    packaged = archive.getinfo(entry.filename)
                    if valid:
                        self.assertEqual(check_apk_entry(file, packaged), offset)
                    else:
                        with self.assertRaises(ValueError):
                            check_apk_entry(file, packaged)


if __name__ == "__main__":
    unittest.main()
