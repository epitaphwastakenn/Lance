use anyhow::{Context, Result, anyhow, bail};
use libloading::os::windows::{LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_USER_DIRS, Library};
use parking_lot::Mutex;
use std::ffi::{CStr, CString, c_char, c_float, c_int, c_short, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use windows::Win32::Storage::FileSystem::GetShortPathNameW;
use windows::Win32::System::LibraryLoader::{AddDllDirectory, RemoveDllDirectory};
use windows::core::PCWSTR;

type ModelNewFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type ModelFreeFn = unsafe extern "C" fn(*mut c_void);
type FindWordFn = unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int;
type RecNewFn = unsafe extern "C" fn(*mut c_void, c_float) -> *mut c_void;
type RecNewGrmFn = unsafe extern "C" fn(*mut c_void, c_float, *const c_char) -> *mut c_void;
type RecSetIntFn = unsafe extern "C" fn(*mut c_void, c_int);
type RecAcceptFn = unsafe extern "C" fn(*mut c_void, *const c_short, c_int) -> c_int;
type RecResultFn = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type RecVoidFn = unsafe extern "C" fn(*mut c_void);
type SetLogLevelFn = unsafe extern "C" fn(c_int);

pub struct VoskApi {
    _lib: Library,
    modelNew: ModelNewFn,
    modelFree: ModelFreeFn,
    findWord: FindWordFn,
    recNew: RecNewFn,
    recNewGrm: RecNewGrmFn,
    recSetMaxAlternatives: RecSetIntFn,
    recSetWords: RecSetIntFn,
    recAccept: RecAcceptFn,
    recResult: RecResultFn,
    recPartial: RecResultFn,
    recFinal: RecResultFn,
    recReset: RecVoidFn,
    recFree: RecVoidFn
}

static apiCache: Mutex<Option<Arc<VoskApi>>> = Mutex::new(None);
static modelCache: Mutex<Option<(PathBuf, Weak<Model>)>> = Mutex::new(None);

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

unsafe fn sym<T: Copy>(lib: &Library, name: &str) -> Result<T> {
    let s = unsafe { lib.get::<T>(name.as_bytes()) }.with_context(|| format!("símbolo {name} ausente em libvosk.dll"))?;
    Ok(*s)
}

impl VoskApi {
    pub fn load(voskDir: &Path) -> Result<Arc<VoskApi>> {
        let mut guard = apiCache.lock();
        if let Some(api) = guard.as_ref() {
            return Ok(api.clone());
        }
        let dllPath = voskDir.join("libvosk.dll");
        if !dllPath.exists() {
            bail!("libvosk.dll não encontrada em {}", voskDir.display());
        }
        let dirWide = wide(voskDir);
        let cookie = unsafe { AddDllDirectory(PCWSTR(dirWide.as_ptr())) };
        let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_USER_DIRS;
        let lib = unsafe { Library::load_with_flags(&dllPath, flags) };
        if !cookie.is_null() {
            unsafe { let _ = RemoveDllDirectory(cookie); }
        }
        let lib = lib.with_context(|| format!("falha ao carregar {}", dllPath.display()))?;
        unsafe {
            let setLogLevel: SetLogLevelFn = sym(&lib, "vosk_set_log_level")?;
            setLogLevel(-1);
            let api = VoskApi {
                modelNew: sym(&lib, "vosk_model_new")?,
                modelFree: sym(&lib, "vosk_model_free")?,
                findWord: sym(&lib, "vosk_model_find_word")?,
                recNew: sym(&lib, "vosk_recognizer_new")?,
                recNewGrm: sym(&lib, "vosk_recognizer_new_grm")?,
                recSetMaxAlternatives: sym(&lib, "vosk_recognizer_set_max_alternatives")?,
                recSetWords: sym(&lib, "vosk_recognizer_set_words")?,
                recAccept: sym(&lib, "vosk_recognizer_accept_waveform_s")?,
                recResult: sym(&lib, "vosk_recognizer_result")?,
                recPartial: sym(&lib, "vosk_recognizer_partial_result")?,
                recFinal: sym(&lib, "vosk_recognizer_final_result")?,
                recReset: sym(&lib, "vosk_recognizer_reset")?,
                recFree: sym(&lib, "vosk_recognizer_free")?,
                _lib: lib
            };
            let api = Arc::new(api);
            *guard = Some(api.clone());
            Ok(api)
        }
    }
}

pub struct Model {
    api: Arc<VoskApi>,
    ptr: *mut c_void
}

unsafe impl Send for Model {}
unsafe impl Sync for Model {}

fn narrowPath(path: &Path) -> Result<CString> {
    if let Some(s) = path.to_str() {
        if s.is_ascii() {
            return Ok(CString::new(s)?);
        }
    }
    let w = wide(path);
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetShortPathNameW(PCWSTR(w.as_ptr()), Some(&mut buf)) } as usize;
    if n == 0 || n >= buf.len() {
        bail!("caminho do modelo inválido: {}", path.display());
    }
    let short = String::from_utf16_lossy(&buf[..n]);
    if !short.is_ascii() {
        bail!("caminho do modelo com caracteres não suportados: {}", path.display());
    }
    Ok(CString::new(short)?)
}

impl Model {
    pub fn load(voskDir: &Path, modelDir: &Path) -> Result<Arc<Model>> {
        let mut guard = modelCache.lock();
        if let Some((dir, weak)) = guard.as_ref() {
            if dir == modelDir {
                if let Some(m) = weak.upgrade() {
                    return Ok(m);
                }
            }
        }
        let api = VoskApi::load(voskDir)?;
        if !modelDir.join("final.mdl").exists() && !modelDir.join("am").exists() {
            bail!("modelo de voz não encontrado em {}", modelDir.display());
        }
        let cpath = narrowPath(modelDir)?;
        let ptr = unsafe { (api.modelNew)(cpath.as_ptr()) };
        if ptr.is_null() {
            bail!("falha ao carregar o modelo de voz em {}", modelDir.display());
        }
        let model = Arc::new(Model { api, ptr });
        *guard = Some((modelDir.to_path_buf(), Arc::downgrade(&model)));
        Ok(model)
    }

    pub fn findWord(&self, word: &str) -> bool {
        let Ok(c) = CString::new(word) else { return false };
        unsafe { (self.api.findWord)(self.ptr, c.as_ptr()) >= 0 }
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        unsafe { (self.api.modelFree)(self.ptr) }
    }
}

pub struct Recognizer {
    model: Arc<Model>,
    ptr: *mut c_void
}

unsafe impl Send for Recognizer {}

impl Recognizer {
    pub fn newGrammar(model: &Arc<Model>, sampleRate: f32, grammarJson: &str) -> Result<Recognizer> {
        let c = CString::new(grammarJson)?;
        let ptr = unsafe { (model.api.recNewGrm)(model.ptr, sampleRate, c.as_ptr()) };
        if ptr.is_null() {
            return Err(anyhow!("o modelo de voz não aceita gramática"));
        }
        let r = Recognizer { model: model.clone(), ptr };
        unsafe { (model.api.recSetWords)(ptr, 1) };
        Ok(r)
    }

    pub fn newFree(model: &Arc<Model>, sampleRate: f32, maxAlternatives: i32) -> Result<Recognizer> {
        let ptr = unsafe { (model.api.recNew)(model.ptr, sampleRate) };
        if ptr.is_null() {
            return Err(anyhow!("falha ao criar o reconhecedor de voz"));
        }
        let r = Recognizer { model: model.clone(), ptr };
        unsafe { (model.api.recSetMaxAlternatives)(ptr, maxAlternatives) };
        Ok(r)
    }

    pub fn setWords(&mut self, on: bool) {
        unsafe { (self.model.api.recSetWords)(self.ptr, on as c_int) }
    }

    pub fn accept(&mut self, samples: &[i16]) -> bool {
        if samples.is_empty() {
            return false;
        }
        unsafe { (self.model.api.recAccept)(self.ptr, samples.as_ptr(), samples.len() as c_int) != 0 }
    }

    fn text(p: *const c_char) -> String {
        if p.is_null() {
            return String::new();
        }
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }

    pub fn result(&mut self) -> String {
        Self::text(unsafe { (self.model.api.recResult)(self.ptr) })
    }

    pub fn partial(&mut self) -> String {
        Self::text(unsafe { (self.model.api.recPartial)(self.ptr) })
    }

    pub fn finalResult(&mut self) -> String {
        Self::text(unsafe { (self.model.api.recFinal)(self.ptr) })
    }

    pub fn reset(&mut self) {
        unsafe { (self.model.api.recReset)(self.ptr) }
    }

    pub fn clear(&mut self) {
        unsafe {
            (self.model.api.recFinal)(self.ptr);
            (self.model.api.recReset)(self.ptr);
        }
    }
}

impl Drop for Recognizer {
    fn drop(&mut self) {
        unsafe { (self.model.api.recFree)(self.ptr) }
    }
}
