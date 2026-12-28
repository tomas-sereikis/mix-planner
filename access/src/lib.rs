//! In the App Store an app may only read what the user has pointed at, and forgets it when it quits unless it keeps a
//! bookmark. A crate of its own, for the app itself is without `unsafe`.
use objc2_foundation::{NSData, NSString, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions, NSURL};
use std::path::{Path, PathBuf};

/// Whether this app is one from the App Store
pub fn is_limited() -> bool {
    std::env::var_os("APP_SANDBOX_CONTAINER_ID").is_some()
}

/// The home folder of the user, also where macOS gives the app one of its own
pub fn home(home: &Path) -> PathBuf {
    let own = home.ancestors().find(|p| p.ends_with("Library/Containers")).and_then(|p| p.parent()?.parent());
    own.unwrap_or(home).into()
}

/// The bookmark of a file or folder that can be read now; `write`: and written to, also later
pub fn keep(path: &Path, write: bool) -> Option<Vec<u8>> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?));
    let only_read = if write { NSURLBookmarkCreationOptions::empty() } else { NSURLBookmarkCreationOptions::SecurityScopeAllowOnlyReadAccess };
    let options = NSURLBookmarkCreationOptions::WithSecurityScope | only_read;
    let kept = url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(options, None, None).ok()?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_folder_is_the_one_of_the_user() {
        for given in ["/Users/me", "/Users/me/Library/Containers/com.some.app/Data"] {
            assert_eq!(home(Path::new(given)), Path::new("/Users/me"));
        }
    }
}
