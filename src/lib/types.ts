export type SearchResult = {
  normalized: string;
  headword: string;
  entry_id: number;
};

export type LookupResponse = {
  exact: SearchResult[];
  prefix: SearchResult[];
};

export type PackStatus = {
  dictionary_id: string;
  entry_count: number;
  word_count: number;
  resource_count: number;
  html_block_count: number;
  audio_word_installed: boolean;
  audio_example_installed: boolean;
  packs_dir: string;
};

export type AudioPackType = "audio_word" | "audio_example";

export type AudioPackOption = {
  packType: AudioPackType;
  title: string;
  description: string;
  sizeBytes: number;
};

export type AudioInstallResult = {
  cancelled: boolean;
  installed: boolean;
  pack_type: AudioPackType;
  size: number;
  sha256: string;
};

export type AudioRemoveResult = {
  removed: boolean;
  pack_type: AudioPackType;
};

export type AudioInstallProgress = {
  pack_type: AudioPackType;
  copied: number;
  total: number;
  percent: number;
};

export type BusyKind = "install" | "remove" | null;
