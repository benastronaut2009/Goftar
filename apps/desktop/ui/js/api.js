const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

export const GoftarAPI = {
  getConfig: () => invoke("get_config"),
  saveConfig: (newConfig) => invoke("save_config", { newConfig }),
  pauseHotkey: () => invoke("pause_hotkey"),
  resumeHotkey: () => invoke("resume_hotkey"),
  listModels: () => invoke("list_available_models"),
  listMicrophones: () => invoke("list_microphones"),
  openModelsFolder: () => invoke("open_models_folder"),
  checkModelReady: () => invoke("check_model_ready"),
  previewPersian: (text) => invoke("preview_persian_processing", { text }),
  setOverlayState: (state) => invoke("set_overlay_state", { state }),
  startRecording: () => invoke("start_recording"),
  cancelRecording: () => invoke("cancel_recording"),
  stopAndTranscribe: () => invoke("stop_and_transcribe"),
  onDictationState: (cb) => listen("dictation-state", (e) => cb(e.payload)),
  onLastTranscription: (cb) => listen("last-transcription", (e) => cb(e.payload)),
  onDictationCancelled: (cb) => listen("dictation-cancelled", () => cb()),
};