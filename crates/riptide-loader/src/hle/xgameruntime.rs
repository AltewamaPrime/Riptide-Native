//! `xgameruntime.dll`: the dynamically loaded console game runtime.
//!
//! The title does not import this DLL; a stub inside the image calls
//! `LoadLibraryExW("xgameruntime.dll")` and then looks up exports such as
//! `InitializeApiImpl` and `QueryApiImpl` with `GetProcAddress`. The loader
//! answers the load with a pseudo handle ([`super::kernel`]) so this name is
//! ours, not the host's.
//!
//! The exports are not implemented yet. `GetProcAddress` logs each unresolved
//! name as `MISSING-EXPORT xgameruntime.dll!<name> from <module>+0x<rva>` and
//! returns null, which is the correct failure shape for a lookup. That tells us
//! which export the title actually resolves before the world, in order, without
//! pretending to implement the runtime.

use super::HleModule;

pub fn module() -> HleModule {
    HleModule {
        dlls: &["xgameruntime.dll", "xgameRuntime.dll"],
        exports: vec![],
    }
}
