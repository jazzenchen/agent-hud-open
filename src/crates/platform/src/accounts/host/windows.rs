use super::*;

#[test]
fn trae_cache_locked_destination_keeps_previous_data() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("data");
    crate::os::private_directory(&folder).unwrap();
    let path = folder.join("cache.json");
    fs::write(&path, b"old").unwrap();
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    assert!(replace_trae_cache(&path, b"new").is_err());
    drop(lock);
    assert_eq!(fs::read(&path).unwrap(), b"old");
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
}
