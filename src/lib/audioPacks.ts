import type { AudioPackOption, AudioPackType, PackStatus } from "./types";

export const AUDIO_PACKS: AudioPackOption[] = [
  {
    packType: "audio_word",
    title: "单词发音包",
    description: "词条中的英式和美式单词读音。",
    sizeBytes: 376_904_102,
  },
  {
    packType: "audio_example",
    title: "例句音频包",
    description: "词条中的例句朗读音频。",
    sizeBytes: 975_416_877,
  },
];

export function packOption(packType: AudioPackType): AudioPackOption {
  return AUDIO_PACKS.find((option) => option.packType === packType) ?? AUDIO_PACKS[0];
}

export function isPackInstalled(
  status: PackStatus | null,
  packType: AudioPackType,
): boolean {
  if (!status) return false;
  return packType === "audio_word"
    ? status.audio_word_installed
    : status.audio_example_installed;
}

export function formatMegabytes(bytes: number): string {
  return (bytes / 1_000_000).toFixed(1) + " MB";
}
