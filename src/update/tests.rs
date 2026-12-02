use super::*;

fn v(t: &str) -> Version {
    Version::parse(t).unwrap()
}

#[test]
fn versions_parse_and_print() {
    assert_eq!(v("1.2.3"), Version { major: 1, minor: 2, patch: 3, pre: vec![] });
    assert_eq!(v("v0.2.0-rc.1").to_string(), "0.2.0-rc.1");
    assert_eq!(v("1.0.0+build.5").to_string(), "1.0.0");
    for bad in ["", "1", "1.2", "1.2.3.4", "01.2.3", "1.2.x", "1.2.3-", "1.2.3-a..b", "-1.2.3", "1.2.3-ä"] {
        assert!(Version::parse(bad).is_err(), "{bad}");
    }
    assert_eq!(Version::running().to_string(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn versions_follow_semver_precedence() {
    let order = [
        "0.1.0",
        "0.1.1",
        "0.2.0-alpha",
        "0.2.0-alpha.1",
        "0.2.0-alpha.beta",
        "0.2.0-beta",
        "0.2.0-beta.2",
        "0.2.0-beta.11",
        "0.2.0-rc.1",
        "0.2.0",
        "0.10.0",
        "1.0.0",
    ];
    for w in order.windows(2) {
        assert!(v(w[0]) < v(w[1]), "{} < {}", w[0], w[1]);
    }
    assert_eq!(v("1.0.0+a").cmp(&v("1.0.0+b")), Ordering::Equal);
}

/// A release of the API's list, with its two files (or none).
pub(crate) fn release(tag: &str, prerelease: bool, draft: bool, assets: bool) -> serde_json::Value {
    let version = tag.trim_start_matches('v');
    let base = format!("{DOWNLOAD_PREFIX}{tag}/");
    let assets = if assets {
        serde_json::json!([
            {"name": program_name(version), "browser_download_url": format!("{base}{}", program_name(version)),
             "url": format!("{ASSET_API_PREFIX}101"), "size": 3},
            {"name": "SHA256SUMS.txt", "browser_download_url": format!("{base}SHA256SUMS.txt"),
             "url": format!("{ASSET_API_PREFIX}102"), "size": 2},
            {"name": format!("Fenestra-{version}-windows-x64.zip"),
             "browser_download_url": format!("{base}Fenestra-{version}-windows-x64.zip"),
             "url": format!("{ASSET_API_PREFIX}103"), "size": 5},
        ])
    } else {
        serde_json::json!([])
    };
    serde_json::json!({
        "tag_name": tag, "name": format!("Fenestra {version}"), "body": "Notes", "draft": draft,
        "prerelease": prerelease, "html_url": format!("https://github.com/{REPOSITORY}/releases/tag/{tag}"),
        "published_at": "2026-12-02T10:00:00Z", "assets": assets,
    })
}

fn select(list: &[serde_json::Value], channel: UpdateChannel, current: &str) -> Option<String> {
    let json = serde_json::to_vec(list).unwrap();
    select_release(&json, channel, &v(current)).unwrap().map(|r| r.version)
}

#[test]
fn the_newest_release_of_the_channel_is_offered() {
    let list = [
        release("v0.3.0-rc.1", true, false, true),
        release("v0.2.1", false, false, true),
        release("v0.2.0", false, false, true),
        release("v0.4.0", false, true, true),       // a draft
        release("v0.3.5", false, false, false),     // files missing
        release("nightly", true, false, true),      // not a version tag
        release("v0.3.1-beta", false, false, true), // a prerelease label without the flag
        release("vv0.4.1", false, false, true),     // not exactly v<version>
        release("0.4.2", false, false, true),       // no v
        release("v0.4.3+build.1", false, false, true),
        {
            let mut empty = release("v0.4.4", false, false, true);
            empty["assets"][0]["size"] = 0.into();
            empty
        },
    ];
    assert_eq!(select(&list, UpdateChannel::Stable, "0.2.0").as_deref(), Some("0.2.1"));
    assert_eq!(select(&list, UpdateChannel::Prerelease, "0.2.0").as_deref(), Some("0.3.1-beta"));
    assert_eq!(select(&list, UpdateChannel::Stable, "0.2.1"), None);
    assert_eq!(select(&list, UpdateChannel::Stable, "0.9.0"), None);
    // The release of a prerelease that runs is newer.
    assert_eq!(
        select(&[release("v0.3.0", false, false, true)], UpdateChannel::Stable, "0.3.0-rc.1").as_deref(),
        Some("0.3.0")
    );
}

#[test]
fn foreign_download_addresses_are_ignored() {
    let mut r = release("v0.2.1", false, false, true);
    r["assets"][0]["browser_download_url"] = "https://example.com/Fenestra-0.2.1-windows-x64.exe".into();
    assert_eq!(select(&[r], UpdateChannel::Stable, "0.2.0"), None);
    // An asset of another tag is not accepted for this release.
    let mut r = release("v0.2.1", false, false, true);
    r["assets"][0]["browser_download_url"] = format!("{DOWNLOAD_PREFIX}v0.1.0/Fenestra-0.2.1-windows-x64.exe").into();
    assert_eq!(select(&[r], UpdateChannel::Stable, "0.2.0"), None);
}

#[test]
fn only_genuine_releases_are_trusted() {
    let json = serde_json::to_vec(&[release("v0.2.1", false, false, true)]).unwrap();
    let info = select_release(&json, UpdateChannel::Stable, &v("0.2.0")).unwrap().unwrap();
    assert!(info.is_genuine());
    let bad: [fn(&mut ReleaseInfo); 13] = [
        |r| r.program_asset = "https://api.github.com/repos/someone/else/releases/assets/101".into(),
        |r| r.checksums_asset = format!("{ASSET_API_PREFIX}102/../103"),
        |r| r.program_asset = String::new(),
        |r| r.checksums_asset = r.program_asset.clone(),
        |r| r.program = "..\\evil.exe".into(),
        |r| r.program_url = "https://evil.example/Fenestra-0.2.1-windows-x64.exe".into(),
        |r| r.checksums_url = format!("{DOWNLOAD_PREFIX}v9.9.9/SHA256SUMS.txt"),
        |r| r.tag = "v0.2.2".into(),
        |r| r.version = "0.2.1+x".into(),
        |r| r.page = "file:///C:/Windows/System32/cmd.exe".into(),
        |r| r.page = format!("{RELEASE_PAGE_PREFIX}tag/v0.2.1 \"x"),
        |r| r.program_size = 0,
        |r| r.program_size = MAX_PROGRAM_SIZE as u64 + 1,
    ];
    for change in bad {
        let mut r = info.clone();
        change(&mut r);
        assert!(!r.is_genuine(), "{r:?}");
    }
}

#[test]
fn files_need_an_api_address_of_the_repository() {
    for url in ["", "https://api.github.com/repos/someone/else/releases/assets/101", "https://evil.example/101"] {
        let mut r = release("v0.2.1", false, false, true);
        r["assets"][0]["url"] = url.into();
        assert_eq!(select(&[r], UpdateChannel::Stable, "0.2.0"), None, "{url}");
    }
    assert!(is_asset_api_url(&format!("{ASSET_API_PREFIX}723800916")));
    for bad in ["", "x", "1/2", "12a", "-1", &"9".repeat(21)] {
        assert!(!is_asset_api_url(&format!("{ASSET_API_PREFIX}{bad}")), "{bad}");
    }
}

#[test]
fn downloads_are_only_redirected_to_githubs_storage() {
    for good in [
        "https://objects.githubusercontent.com/github-production-release-asset/1?X-Amz-Signature=a",
        "https://release-assets.githubusercontent.com/github-production-release-asset/1/2?sp=r&sig=b",
        "https://github-releases.githubusercontent.com/1/2",
        "https://objects.githubusercontent.com:443/x",
        "https://Objects.GitHubUserContent.com/x",
    ] {
        assert!(is_storage_redirect(good), "{good}");
    }
    for bad in [
        "http://objects.githubusercontent.com/x",
        "https://objects.githubusercontent.com.evil.example/x",
        "https://evil.example/objects.githubusercontent.com",
        "https://user@objects.githubusercontent.com/x",
        "https://objects.githubusercontent.com:8443/x",
        "https://objects.githubusercontent.com/x#y",
        "https://objects.githubusercontent.com/a b",
        "https://api.github.com/x",
        "/relative",
        "",
    ] {
        assert!(!is_storage_redirect(bad), "{bad}");
    }
}

#[test]
fn release_details_are_kept() {
    let mut r = release("v0.2.1", false, false, true);
    r["body"] = "ä".repeat(MAX_NOTES_LEN).into();
    let json = serde_json::to_vec(&[r]).unwrap();
    let info = select_release(&json, UpdateChannel::Stable, &v("0.2.0")).unwrap().unwrap();
    assert_eq!(info.tag, "v0.2.1");
    assert_eq!(info.program, "Fenestra-0.2.1-windows-x64.exe");
    assert!(info.program_url.ends_with("/v0.2.1/Fenestra-0.2.1-windows-x64.exe"));
    assert!(info.checksums_url.ends_with("/v0.2.1/SHA256SUMS.txt"));
    assert_eq!(info.program_asset, format!("{ASSET_API_PREFIX}101"));
    assert_eq!(info.checksums_asset, format!("{ASSET_API_PREFIX}102"));
    assert_eq!(info.program_size, 3);
    assert!(info.notes.len() <= MAX_NOTES_LEN + '…'.len_utf8());
    assert!(info.page.starts_with(RELEASE_PAGE_PREFIX));
    assert!(select_release(b"{\"message\":\"API rate limit exceeded\"}", UpdateChannel::Stable, &v("0.2.0")).is_err());
}

#[test]
fn checksums_are_found_by_file_name() {
    let hash = "A".repeat(64);
    let sums = format!(
        "{} *Fenestra-0.2.1-windows-x64.zip\r\n{hash}  Fenestra-0.2.1-windows-x64.exe\r\nbad Fenestra-0.2.2.exe\n",
        "b".repeat(64)
    );
    assert_eq!(expected_sha256(&sums, "Fenestra-0.2.1-windows-x64.exe"), Some("a".repeat(64)));
    assert_eq!(expected_sha256(&sums, "Fenestra-0.2.1-windows-x64.zip"), Some("b".repeat(64)));
    assert_eq!(expected_sha256(&sums, "Fenestra-0.2.2.exe"), None);
    assert_eq!(expected_sha256(&sums, "missing.exe"), None);
    assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

#[test]
fn refusals_say_what_to_do() {
    let no_token = refused(404, false, "die Releases").unwrap();
    assert!(no_token.contains("privat") && no_token.contains(CREDENTIAL), "{no_token}");
    let with_token = refused(404, true, "die Releases").unwrap();
    assert!(with_token.contains("keinen Zugriff") && with_token.contains(REPOSITORY), "{with_token}");
    assert!(refused(401, true, "x").unwrap().contains("abgelaufen"));
    assert!(refused(429, false, "x").unwrap().contains("Limit"));
    assert_eq!(refused(500, true, "x"), None);
    assert!(moved(301).contains("umbenannt"));
}

#[test]
fn the_interval_is_clamped_and_times_are_words() {
    assert_eq!(interval_secs(0), 3600);
    assert_eq!(interval_secs(6), 6 * 3600);
    assert_eq!(interval_secs(10_000), 720 * 3600);
    assert_eq!(ago(100, 130), "gerade eben");
    assert_eq!(ago(0, 60), "vor 1 Minute");
    assert_eq!(ago(0, 7300), "vor 2 Stunden");
    assert_eq!(ago(0, 86_400), "vor 1 Tag");
    assert_eq!(ago(0, 3 * 86_400), "vor 3 Tagen");
    assert_eq!(ago(200, 100), "gerade eben");
}

#[test]
fn only_release_pages_are_opened() {
    assert!(is_release_page(RELEASES_PAGE));
    assert!(is_release_page(&format!("{RELEASE_PAGE_PREFIX}tag/v0.2.0")));
    for bad in [
        "https://github.com/axelcypher/other/releases",
        "file:///C:/x",
        "https://github.com/axelcypher/fenestra-rdp/releases/x y",
    ] {
        assert!(!is_release_page(bad), "{bad}");
    }
}
