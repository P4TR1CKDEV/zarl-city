//! Release selection is repeated at install time. The UI supplies a tag, never URLs.
use super::*;
use serde::de::DeserializeOwned;

// v0.4.15 introduced the shared launcher/core build stamp.
const FIRST_PAIRED_BUILD: &str = "0.4.15";

fn stable(tag: &str) -> Option<SemVer> {
    let version = parse_semver(tag)?;
    (tag == format!("v{}.{}.{}", version.major, version.minor, version.patch)).then_some(version)
}

// ZARL Windows previews use vMAJOR.MINOR.PATCH-N with a positive build number.
// Never accept path components, aliases, metadata or tags mislabelled on GitHub.
fn preview_version(tag: &str) -> Option<SemVer> {
    let (core, suffix) = tag.split_once('-')?;
    stable(core)?;
    let n = suffix.parse::<u64>().ok()?;
    (n > 0 && n.to_string() == suffix).then(|| parse_semver(tag))?
}

fn rollback_version(tag: &str) -> Result<SemVer> {
    let version = stable(tag).context("Choose a stable release tag such as v0.6.2")?;
    ensure!(
        version >= parse_semver(FIRST_PAIRED_BUILD).unwrap()
            && version < parse_semver(CURRENT_VERSION).context("Invalid launcher version")?,
        "Choose an older ZARL release from v{FIRST_PAIRED_BUILD} onward"
    );
    Ok(version)
}

pub(super) fn response_text(response: reqwest::blocking::Response, limit: u64) -> Result<String> {
    ensure!(
        allowed_update_url(response.url().as_str()),
        "Unexpected release host"
    );
    let mut text = String::new();
    response.take(limit + 1).read_to_string(&mut text)?;
    ensure!(
        text.len() as u64 <= limit,
        "Release response exceeds size limit"
    );
    Ok(text)
}

fn fetch<T: DeserializeOwned>(source: Source, suffix: &str) -> Result<T> {
    let client = http_client(Duration::from_secs(20))?;
    let request = client.get(format!("{}{suffix}", source.api()))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28");
    let name = source.name();
    let response = request
        .send()
        .with_context(|| format!("Checking {name} for releases"))?;
    if suffix == "/latest" && response.status().as_u16() == 404 {
        anyhow::bail!("No stable ZARL CITY release found on GitHub.");
    }
    ensure!(
        response.status().is_success(),
        "{name} returned HTTP {}",
        response.status()
    );
    serde_json::from_str(&response_text(response, 8 * 1024 * 1024)?)
        .with_context(|| format!("Parsing {name} release metadata"))
}

fn info(source: Source, release: GitHubRelease, requested: Option<&str>) -> Result<UpdateInfo> {
    channel_info(source, release, requested, false)
}

fn channel_info(source: Source, release: GitHubRelease, requested: Option<&str>, preview: bool) -> Result<UpdateInfo> {
    let tag = release.tag_name.as_str();
    ensure!(
        !release.draft && release.prerelease == preview &&
        if preview { preview_version(tag).is_some() } else { stable(tag).is_some() },
        "Release does not match the selected channel"
    );
    if let Some(expected) = requested {
        ensure!(
            tag == expected,
            "Requested {expected}, but {} returned {tag}",
            source.name()
        );
    }
    let page = source.page();
    let release_url = format!("{page}/tag/{tag}");
    ensure!(release.html_url == release_url, "Unexpected release page");
    let asset = |name: &str| -> Result<&GitHubAsset> {
        let mut matches = release
            .assets
            .iter()
            .filter(|a| a.name.eq_ignore_ascii_case(name));
        let file = matches
            .next()
            .with_context(|| format!("{tag} is missing {name}"))?;
        ensure!(
            matches.next().is_none() && file.name == name,
            "Ambiguous release asset {name}"
        );
        ensure!(
            file.browser_download_url == format!("{page}/download/{tag}/{name}"),
            "Unexpected {name} URL for {tag}"
        );
        Ok(file)
    };
    let zip = asset(ASSET_NAME)?;
    let sums = asset(CHECKSUMS_NAME)?;
    ensure!(
        (1..=MAX_RELEASE_ZIP).contains(&zip.size) && (1..=65536).contains(&sums.size),
        "Invalid release asset size"
    );
    let latest_version = tag[1..].to_owned();
    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_owned(),
        update_available: is_newer(CURRENT_VERSION, &latest_version),
        latest_version,
        release_name: release
            .name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| tag.to_owned()),
        release_url,
        notes: release.body.unwrap_or_default(),
        asset_url: Some(zip.browser_download_url.clone()),
        asset_size: Some(zip.size),
        checksums_url: Some(sums.browser_download_url.clone()),
        source: source.name().to_owned(),
    })
}

pub(super) fn release(source: Source, tag: Option<&str>) -> Result<UpdateInfo> {
    let suffix = match tag {
        Some(tag) => {
            ensure!(stable(tag).is_some(), "Invalid release tag");
            format!("/tags/{tag}")
        }
        None => "/latest".to_owned(),
    };
    info(source, fetch(source, &suffix)?, tag)
}

fn select_preview(source: Source, releases: Vec<GitHubRelease>) -> Result<UpdateInfo> {
    releases.into_iter().filter_map(|release| {
        let version = preview_version(&release.tag_name)?;
        let info = channel_info(source, release, None, true).ok()?;
        Some((version, info))
    }).max_by(|a,b| a.0.cmp(&b.0)).map(|(_,info)| info)
      .context("No complete Windows preview found on GitHub")
}

pub(super) fn preview(source: Source) -> Result<UpdateInfo> {
    select_preview(source, fetch(source, "?per_page=100")?)
}

pub(super) fn rollback(tag: &str) -> Result<UpdateInfo> {
    rollback_version(tag)?;
    release(Source::GitHub, Some(tag))
}

fn eligible(source: Source, releases: Vec<GitHubRelease>) -> Vec<UpdateInfo> {
    let mut versions = std::collections::BTreeMap::new();
    for release in releases {
        if let Ok(version) = rollback_version(&release.tag_name)
            && let Ok(info) = info(source, release, None)
        {
            versions.entry(version).or_insert(info);
        }
    }
    versions.into_values().rev().collect()
}

fn list(source: Source) -> Result<Vec<UpdateInfo>> {
    let suffix = match source {
        Source::GitHub => "?per_page=100",
    };
    Ok(eligible(source, fetch(source, suffix)?))
}

pub fn previous_releases() -> Result<Vec<UpdateInfo>> {
    list(Source::GitHub)
}

// The checksum authenticates the ZIP against the release metadata. Check the
// actual payload as well to catch mislabelled or mixed release artifacts.
pub(super) fn build_stamp(exe: &[u8]) -> Result<&[u8]> {
    ensure!(exe.starts_with(b"MZ"), "Not a ZARL executable");
    let mut stamp = None;
    for (offset, _) in exe.iter().enumerate().filter(|(_, b)| **b == b'Z') {
        let Some(id) = exe[offset..]
            .strip_prefix(b"ZARL-BUILD-ID:")
            .and_then(|tail| tail.get(..28))
        else {
            continue;
        };
        if id[..12].iter().all(u8::is_ascii_hexdigit)
            && id[12] == b'-'
            && id[13..27].iter().all(u8::is_ascii_digit)
            && id[27] == b';'
        {
            ensure!(
                stamp.is_none_or(|prev| prev == id),
                "Conflicting ZARL build IDs"
            );
            stamp = Some(id);
        }
    }
    stamp.context("Missing ZARL build ID")
}

// A suffix alone does not prove this is a self-update artifact. The runner
// also carries a build ID, so require the launcher's config filename as well.
pub(super) fn launcher_backup(bytes: &[u8]) -> bool {
    const CONFIG: &[u8] = b"launcher-config.json";
    build_stamp(bytes).is_ok() && bytes.windows(CONFIG.len()).any(|word| word == CONFIG)
}

pub(super) fn verify_pair(tag: &str, core: &[u8], launcher: &[u8]) -> Result<()> {
    let version = stable(tag).or_else(|| preview_version(tag)).context("Invalid release tag")?;
    if !version.pre.is_empty() {
        let key: Vec<u8> = format!("ProductVersion\0").encode_utf16().flat_map(u16::to_le_bytes).collect();
        let value: Vec<u8> = format!("{}\0", &tag[1..]).encode_utf16().flat_map(u16::to_le_bytes).collect();
        ensure!(launcher.windows(key.len()).enumerate().any(|(i, bytes)| {
            if bytes != key { return false; }
            let pos = (i + key.len() + 3) & !3;
            launcher.get(pos..).is_some_and(|s| s.starts_with(&value))
        }), "Downloaded preview launcher does not report version {tag}");
    }
    ensure!(
        build_stamp(core)? == build_stamp(launcher)?,
        "Launcher and runner builds do not match"
    );
    // Tauri writes both file and product versions in VS_FIXEDFILEINFO.
    // Include its resource key and padding to avoid matching a stray DWORD.
    let ms =
        u32::from(u16::try_from(version.major)?) << 16 | u32::from(u16::try_from(version.minor)?);
    let ls = u32::from(u16::try_from(version.patch)?) << 16;
    let fixed: Vec<u8> = [0xfeef04bd, 0x10000, ms, ls, ms, ls]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let key = b"V\0S\0_\0V\0E\0R\0S\0I\0O\0N\0_\0I\0N\0F\0O\0\0\0\0\0";
    ensure!(
        launcher.iter().enumerate().any(|(i, byte)| *byte == 0xbd
            && launcher[..i].ends_with(key)
            && launcher[i..].starts_with(&fixed)),
        "Downloaded launcher does not report version {tag}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(source: Source, tag: &str) -> GitHubRelease {
        GitHubRelease {
            tag_name: tag.into(),
            name: None,
            body: None,
            html_url: format!("{}/tag/{tag}", source.page()),
            draft: false,
            prerelease: false,
            assets: [ASSET_NAME, CHECKSUMS_NAME]
                .map(|name| GitHubAsset {
                    name: name.into(),
                    size: 42,
                    browser_download_url: format!("{}/download/{tag}/{name}", source.page()),
                })
                .into(),
        }
    }

    #[test]
    fn preview_requires_matched_metadata_and_sorts_build_numbers() {
        let src = Source::GitHub;
        let candidate = |tag| { let mut r=fixture(src,tag); r.prerelease=true; r };
        let mut draft=candidate("v0.9.0-1"); draft.draft=true;
        let mut incomplete=candidate("v0.8.0-12"); incomplete.assets.clear();
        let mut wrong=candidate("v0.8.0-11"); wrong.html_url.push_str("/bad");
        let best=select_preview(src,vec![draft,incomplete,wrong,fixture(src,"v1.0.0"),
            candidate("v0.8.0-10"),candidate("v0.8.0-2")]).unwrap();
        assert_eq!(best.latest_version,"0.8.0-10");
        for tag in ["v1.0.0", "v1.0.0-01", "v1.0.0-0", "v1.0.0-1/..", "v1.0.0-1+x"] {
            assert!(select_preview(src,vec![candidate(tag)]).is_err());
        }
        assert!(info(src,candidate("v1.0.0-1"),None).is_err());
        assert!(select_preview(src,vec![fixture(src,"v1.0.0-1")]).is_err());
    }

    #[test]
    fn accepts_only_canonical_paired_older_versions() {
        for tag in [
            "0.5.0",
            "v0.5",
            "v00.5.0",
            "V0.5.0",
            "v0.5.0 ",
            "v0.5.0/../",
            "v0.5.0+local",
            "v0.5.1-beta",
            "v0.4.14",
            "v999.0.0",
            &format!("v{CURRENT_VERSION}"),
        ] {
            assert!(rollback_version(tag).is_err(), "{tag}");
        }
        assert!(rollback_version("v0.4.15").is_ok());
    }

    #[test]
    fn history_excludes_incomplete_drafts_and_duplicates_and_sorts_numerically() {
        let source = Source::GitHub;
        let mut input: Vec<_> = [
            "v0.4.15", "v0.5.0", "v0.4.15", "v0.4.10", "v0.5.1", "v0.5.2", "v0.5.3", "v0.5.4",
        ]
        .map(|tag| fixture(source, tag))
        .into();
        input[4].draft = true;
        input[5].prerelease = true;
        input[6].assets.pop();
        input[7].assets.remove(0);
        assert_eq!(
            eligible(source, input)
                .into_iter()
                .map(|i| i.latest_version)
                .collect::<Vec<_>>(),
            ["0.5.0", "0.4.15"]
        );
    }

    #[test]
    fn github_must_match_requested_tag_and_all_urls() {
        let github = Source::GitHub;
        let tag = "v0.5.0";
        assert!(info(github, fixture(github, tag), Some(tag)).is_ok());
        assert!(info(github, fixture(github, tag), Some("v0.5.1")).is_err());
        let mut bad = fixture(github, tag);
        bad.assets[1].browser_download_url = bad.assets[1].browser_download_url.replace(REPO, "other/project");
        assert!(info(github, bad, Some(tag)).is_err());
        let mut dup = fixture(github, tag);
        dup.assets.push(fixture(github, tag).assets.remove(0));
        assert!(info(github, dup, Some(tag)).is_err());
    }

    #[test]
    fn launcher_must_match_tag_and_core_stamp() {
        let core = b"MZ...ZARL-BUILD-ID:123456789abc-20261212000000;";
        let mut exe = core.to_vec();
        for c in "VS_VERSION_INFO\0\0".encode_utf16() {
            exe.extend(c.to_le_bytes());
        }
        for word in [0xfeef04bdu32, 0x10000, 5, 0, 5, 0] {
            exe.extend(word.to_le_bytes());
        }
        verify_pair("v0.5.0", core, &exe).unwrap();
        assert!(verify_pair("v0.5.1", core, &exe).is_err());
        exe[20] = b'f';
        assert!(verify_pair("v0.5.0", core, &exe).is_err());
        assert!(build_stamp(b"MZ...ZARL-BUILD-ID:dev;").is_err());
    }

    #[test]
    fn missing_or_null_title_and_notes_use_the_release_tag() {
        for nullable in [false, true] {
            let mut json = serde_json::json!({
                "tag_name":"v0.5.0", "draft":false, "prerelease":false,
                "html_url":"https://github.com/P4TR1CKDEV/zarl-city/releases/tag/v0.5.0"
            });
            if nullable {
                json["name"] = serde_json::Value::Null;
                json["body"] = serde_json::Value::Null;
            }
            let mut release: GitHubRelease = serde_json::from_value(json).unwrap();
            release.assets = fixture(Source::GitHub, "v0.5.0").assets;
            let result = info(Source::GitHub, release, None).unwrap();
            assert_eq!(result.release_name, "v0.5.0");
            assert_eq!(result.notes, "");
        }
    }

    #[test]
    #[ignore = "Read the actual GitHub stable and preview feeds"]
    fn live_channel_selection() {
        let stable = check(false).unwrap();
        let preview = check(true).unwrap();
        println!("Stable {} | Preview {}",stable.latest_version,preview.latest_version);
        assert!(preview_version(&format!("v{}",preview.latest_version)).is_some());
        assert!(!stable.latest_version.contains('-'));
        if let Ok(expected) = std::env::var("ZARL_EXPECT_PREVIEW") {
            assert_eq!(preview.latest_version, expected);
        }
    }

    #[test]
    #[ignore = "Live read-only request to both release hosts"]
    fn official_history_and_github_tags_are_usable() {
        for source in [Source::GitHub] {
            let history = list(source).unwrap();
            let first = history.first().expect("no eligible versions");
            let tag = format!("v{}", first.latest_version);
            let exact = release(source, Some(&tag)).unwrap();
            assert_eq!(first.asset_url, exact.asset_url);
            assert_eq!(first.checksums_url, exact.checksums_url);
            assert_eq!(first.asset_size, exact.asset_size);
            println!("{source:?}: {} releases through {tag}", history.len());
        }
    }
}

