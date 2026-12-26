//! In the App Store an app may only read what the user has pointed at, and forgets it when it quits unless it keeps a
//! bookmark. A crate of its own, for the app itself is without `unsafe`.
use objc2_foundation::{NSData, NSString, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions, NSURL};
use std::path::{Path, PathBuf};

/// Whether this app is one from the App Store
pub fn is_limited() -> bool {
    std::env::var_os("APP_SANDBOX_CONTAINER_ID").is_some()
}

/// The bookmark of a file or folder that can be read now
pub fn keep(path: &Path) -> Option<Vec<u8>> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?));
    let only_read = NSURLBookmarkCreationOptions::WithSecurityScope | NSURLBookmarkCreationOptions::SecurityScopeAllowOnlyReadAccess;
    let kept = url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(only_read, None, None).ok()?;
    Some(kept.to_vec())
}

/// Makes it readable until the app quits, and tells where it is now. None: it is not there, e.g. its disk is not connected
pub fn open(kept: &[u8]) -> Option<PathBuf> {
    let options = NSURLBookmarkResolutionOptions::WithSecurityScope | NSURLBookmarkResolutionOptions::WithoutUI | NSURLBookmarkResolutionOptions::WithoutMounting;
    // SAFETY: a null pointer is allowed where nobody asks whether the bookmark is old
    let url = unsafe {
        NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(&NSData::with_bytes(kept), options, None, std::ptr::null_mut())
    }
    .ok()?;
    // SAFETY: never given back, so there is nothing to keep in balance
    let opened = unsafe { url.startAccessingSecurityScopedResource() };
    opened.then(|| url.path().map(|p| PathBuf::from(p.to_string())))?
}
