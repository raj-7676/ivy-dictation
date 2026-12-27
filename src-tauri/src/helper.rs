//! The helper model: a small model that guesses the next words, so the speech model can check several of them in one
//! pass instead of writing one word per pass (vendor/llama-cpp-sys-2/llama.cpp/tools/mtmd/ivy-helper.cpp). The text
//! stays the speech model's own. Every pass reads the whole speech model (1.8 GB) from memory, so fewer passes mean
//! both a shorter wait and less work for the graphics card.

use std::ffi::CString;
use std::path::Path;

use llama_cpp_sys_2 as sys;

/// Most words guessed at once: the helper was trained on blocks of 8, the last known one and 7 guesses.
pub const MAX_GUESS: usize = 7;

pub struct Helper(*mut sys::mtmd_ivy_helper);

impl Helper {
    /// For the speech model's context `lctx`, on the same device. Must be dropped before that context is freed.
    pub fn load(lctx: *mut sys::llama_context, path: &Path, threads: i32) -> Option<Helper> {
        let path = CString::new(path.to_str()?).ok()?;
        let h = unsafe { sys::mtmd_ivy_helper_init(lctx, path.as_ptr(), threads) };
        (!h.is_null()).then_some(Helper(h))
    }

    /// Tells the helper what the speech model just read: the first `n` tokens of its last pass, now at `pos`.
    pub fn read(&self, pos: i32, n: i32) {
        unsafe { sys::mtmd_ivy_helper_read(self.0, pos, n) };
    }

    /// Up to `max` guesses for what follows the token `last` at `pos`, each with how sure the helper is (0 to 1).
    pub fn guess(&self, last: i32, pos: i32, max: usize) -> Vec<(i32, f32)> {
        let (mut ids, mut sure) = ([0i32; MAX_GUESS], [0f32; MAX_GUESS]);
        let n = unsafe { sys::mtmd_ivy_helper_guess(self.0, last, pos, max.min(MAX_GUESS) as i32, ids.as_mut_ptr(), sure.as_mut_ptr()) };
        ids.into_iter().zip(sure).take(n as usize).collect()
    }

    pub fn forget(&self) {
        unsafe { sys::mtmd_ivy_helper_forget(self.0) };
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        unsafe { sys::mtmd_ivy_helper_free(self.0) };
    }
}
