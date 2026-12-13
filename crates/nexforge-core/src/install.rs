//! Install / update / roll back / remove.
//!
//! download → verify → stage → back up → swap → keep. Nothing is ever
//! extracted straight into AddOns, and a failure part-way restores the
//! previous folders.

use crate::archive;
use crate::error::{Error, IoContext, Result};
use crate::installations::Installation;
use crate::net::{Fetch, Progress};
use crate::paths::{sanitize, AppPaths};
use crate::sources::Release;
use crate::state::{AddonEntry, AddonsFile};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// One kept archive in `backups/<installation>/<addon>/index.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub version: String,
    pub file: String,
    pub saved_at: DateTime<Utc>,
    pub folders: Vec<String>,
    /// True for an archive Nexforge installed (downloaded, or restored by
    /// rollback); false for a zip it made of folders it adopted.
    #[serde(default)]
    pub installed: bool,
    /// [`archive::fingerprint`] of the folders as they were on disk: when
    /// the folders no longer match, they were edited and get their own backup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
}

/// Written before any folder moves, so an interrupted swap can be undone
/// (see [`Engine::recover`]).
#[derive(Debug, Default, Serialize, Deserialize)]
struct SwapManifest {
    #[serde(default)]
    old: Vec<String>,
    #[serde(default)]
    new: Vec<String>,
}

const MANIFEST: &str = "manifest.toml";

/// The swap area for one operation, on the AddOns volume.
fn swap_dir(addons: &Path, op: &str) -> PathBuf {
    addons
        .parent()
        .unwrap_or(addons)
        .join(".nexforge-swap")
        .join(op)
}

/// Where a disabled addon's folders wait: beside AddOns (so moving them is
/// a rename and the game does not load them), one folder per addon so two
/// disabled addons may ship folders of the same name.
fn disabled_dir(addons: &Path, id: &str) -> PathBuf {
    addons
        .parent()
        .unwrap_or(addons)
        .join("AddOns-Disabled")
        .join(sanitize(id))
}

/// Remove a disabled addon's holding folder, and `AddOns-Disabled` itself,
/// once they are empty.
fn tidy_disabled(home: &Path) {
    let _ = std::fs::remove_dir(home);
    if let Some(parent) = home.parent() {
        let _ = std::fs::remove_dir(parent);
    }
}

fn in_use(what: &'static str, path: PathBuf, e: std::io::Error) -> Error {
    Error::io(
        what,
        path,
        std::io::Error::new(
            e.kind(),
            format!("{e}. If the game is running, close it and try again"),
        ),
    )
}

/// The folder an addon's folders are in right now: AddOns, or its holding
/// folder while it is disabled.
pub fn addon_home(installation: &Installation, entry: &AddonEntry) -> PathBuf {
    let addons = installation.addons_dir();
    if entry.disabled {
        disabled_dir(&addons, &entry.id)
    } else {
        addons
    }
}

fn link_error(f: &str) -> Error {
    Error::Other(format!(
        "{f} links to another folder. Nexforge won't change it."
    ))
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct KeptIndex {
    #[serde(default)]
    kept: Vec<Kept>,
}

pub struct Engine {
    fetch: Arc<dyn Fetch>,
    paths: AppPaths,
    /// Previous versions to keep, besides the installed one.
    keep: usize,
}

/// Where an operation applies.
pub struct Target<'a> {
    pub installation: &'a Installation,
    pub state: &'a mut AddonsFile,
    pub state_path: &'a Path,
}

impl Target<'_> {
    fn addons_dir(&self) -> PathBuf {
        self.installation.addons_dir()
    }
}

impl Engine {
    pub fn new(fetch: Arc<dyn Fetch>, paths: AppPaths, keep: usize) -> Self {
        Engine {
            fetch,
            paths,
            keep: keep.max(1),
        }
    }

    fn backup_dir(&self, t: &Target<'_>, addon: &str) -> PathBuf {
        self.paths.backups(&t.installation.id, addon)
    }

    fn read_index(dir: &Path) -> KeptIndex {
        std::fs::read_to_string(dir.join("index.toml"))
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn write_index(dir: &Path, idx: &KeptIndex) -> Result<()> {
        std::fs::create_dir_all(dir).ctx("create", dir)?;
        let body = toml::to_string_pretty(idx).map_err(|e| Error::Other(e.to_string()))?;
        let p = dir.join("index.toml");
        let tmp = dir.join("index.toml.tmp");
        std::fs::write(&tmp, body).ctx("write", &tmp)?;
        std::fs::rename(&tmp, &p).ctx("save", &p)
    }

    /// Kept versions of an addon, newest first.
    pub fn kept_versions(&self, t: &Target<'_>, addon: &str) -> Vec<Kept> {
        self.kept_for(&t.installation.id, addon)
    }

    /// Kept versions of an addon in an installation, newest first.
    pub fn kept_for(&self, installation_id: &str, addon: &str) -> Vec<Kept> {
        let mut k = Self::read_index(&self.paths.backups(installation_id, addon)).kept;
        k.sort_by_key(|a| std::cmp::Reverse(a.saved_at));
        k
    }

    /// Download `release` and install it as `entry` (new or existing).
    pub async fn install(
        &self,
        t: &mut Target<'_>,
        entry: AddonEntry,
        release: &Release,
        progress: Progress<'_>,
    ) -> Result<AddonEntry> {
        if release.download_url.is_empty() {
            return Err(Error::Other(format!(
                "{} {} has no download link.",
                entry.name, release.version
            )));
        }
        let tmp = self
            .paths
            .tmp()
            .join(format!("{}.zip", uuid::Uuid::new_v4()));
        let reason = format!("download {} {}", entry.name, release.version);
        let result = async {
            self.fetch
                .download(&release.download_url, &reason, &tmp, progress)
                .await?;
            if let Some(want) = &release.sha256 {
                if !archive::sha256_file(&tmp)?.eq_ignore_ascii_case(want) {
                    return Err(Error::ChecksumMismatch);
                }
            }
            if let Some(want) = &release.md5 {
                if !archive::md5_file(&tmp)?.eq_ignore_ascii_case(want) {
                    return Err(Error::ChecksumMismatch);
                }
            }
            self.apply_archive(t, entry, &tmp, &release.version)
        }
        .await;
        let _ = std::fs::remove_file(&tmp);
        result
    }

    /// Install from an archive already on disk: inspect, stage, back up,
    /// swap, keep the archive, save state.
    pub fn apply_archive(
        &self,
        t: &mut Target<'_>,
        mut entry: AddonEntry,
        zip: &Path,
        version: &str,
    ) -> Result<AddonEntry> {
        let addons = t.addons_dir();
        if !addons.is_dir() {
            return Err(Error::NoInstallation(format!(
                "{} does not exist.",
                addons.display()
            )));
        }
        // Finish anything an earlier crash left half done (the caller holds
        // the state lock, so no other operation is running).
        self.recover_dir(&addons);
        let new_folders = archive::inspect(zip)?;

        // Never overwrite a folder that belongs to another managed addon.
        // Folders reconcile found but could not match (entries without a
        // source) are taken over: they are backed up and swapped like ours.
        let mut absorbed: Vec<String> = Vec::new();
        for f in &new_folders {
            match t.state.owner_of(f) {
                Some(o) if o.id.eq_ignore_ascii_case(&entry.id) => {}
                // A pin on a hand-installed addon means "leave this alone".
                Some(o) if !o.is_managed() && o.pinned => {
                    return Err(Error::FolderOwned {
                        folder: f.clone(),
                        owner: o.name.clone(),
                    })
                }
                Some(o) if !o.is_managed() => absorbed.push(f.clone()),
                Some(o) => {
                    return Err(Error::FolderOwned {
                        folder: f.clone(),
                        owner: o.name.clone(),
                    })
                }
                None if addons.join(f).exists() => return Err(Error::FolderUnmanaged(f.clone())),
                None => {}
            }
        }

        let old = t.state.get(&entry.id).cloned();
        // Its folders are not in AddOns: installing over it would leave two copies.
        if old.as_ref().is_some_and(|o| o.disabled) {
            return Err(Error::Disabled(entry.name));
        }
        let mut old_folders: Vec<String> =
            old.as_ref().map(|o| o.folders.clone()).unwrap_or_default();
        for f in &absorbed {
            if !old_folders.iter().any(|o| o.eq_ignore_ascii_case(f)) {
                old_folders.push(f.clone());
            }
        }
        old_folders.retain(|f| addons.join(f).is_dir());
        let bdir = self.backup_dir(t, &entry.id);

        // Folders the old version had that the new archive does not ship are
        // removed only if a Nexforge-installed archive put them there. An
        // adopted folder may be a separate addon that reconcile grouped in
        // (Spoken's voice packs declare `X-Part-Of: Spoken`), so it stays on
        // disk and gets its own entry.
        let ours: Vec<String> = old
            .as_ref()
            .and_then(|o| {
                Self::read_index(&bdir)
                    .kept
                    .into_iter()
                    .find(|k| k.installed && k.version == o.installed_version)
            })
            .map(|k| k.folders)
            .unwrap_or_default();
        let has = |list: &[String], f: &str| list.iter().any(|x| x.eq_ignore_ascii_case(f));
        let left_in_place: Vec<String> = old_folders
            .iter()
            .filter(|f| !has(&new_folders, f) && !has(&ours, f))
            .cloned()
            .collect();
        old_folders.retain(|f| !has(&left_in_place, f));
        for f in old_folders.iter().chain(&new_folders) {
            if archive::is_link(&addons.join(f)) {
                return Err(link_error(f));
            }
        }

        let backup_version = old
            .as_ref()
            .map(|o| o.installed_version.clone())
            .or_else(|| {
                absorbed
                    .first()
                    .and_then(|f| t.state.owner_of(f))
                    .map(|o| o.installed_version.clone())
            })
            .unwrap_or_default();

        // 3. Stage.
        let op = uuid::Uuid::new_v4().to_string();
        let staging = self.paths.staging().join(&op);
        archive::extract(zip, &staging, &new_folders)?;

        // 5a. Make sure the version being replaced can be restored.
        if !old_folders.is_empty() {
            self.ensure_backup(&bdir, &addons, &backup_version, &old_folders, Some(version))?;
        }

        // 5c. Keep this archive before touching AddOns: it is the "previous
        // version" next time, and a full data drive fails here, not mid-swap.
        let kept_new = match self.keep_archive(&bdir, zip, version, &new_folders) {
            Ok(n) => n,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&staging);
                return Err(e);
            }
        };

        // 5b/6. Swap, on the AddOns volume so the final step is a rename.
        let swap = swap_dir(&addons, &op);
        let swap_result = Self::swap(&addons, &staging, &swap, &old_folders, &new_folders);
        let _ = std::fs::remove_dir_all(&staging);
        if let Err(e) = swap_result {
            if kept_new {
                self.forget(&bdir, version);
            }
            drop_swap(&swap);
            return Err(e);
        }
        self.set_fingerprint(&bdir, version, archive::fingerprint(&addons, &new_folders));

        // 7. State, saved while the old folders are still set aside: if the
        // list cannot be written, they go back and nothing has changed.
        let mut next = t.state.clone();
        entry.installed_version = version.to_string();
        entry.installed_at = Some(Utc::now());
        entry.folders = order_folders(new_folders.clone(), &entry.name);
        entry.disabled = false;
        if let Some(o) = &old {
            entry.pinned = o.pinned;
            if entry.ids.is_empty() {
                entry.ids = o.ids.clone();
            }
        }
        match next.get_mut(&entry.id) {
            Some(slot) => *slot = entry.clone(),
            None => next.addons.push(entry.clone()),
        }
        for other in next
            .addons
            .iter_mut()
            .filter(|a| !a.is_managed() && !a.disabled)
        {
            other
                .folders
                .retain(|f| !absorbed.iter().any(|x| x.eq_ignore_ascii_case(f)));
        }
        next.addons
            .retain(|a| a.is_managed() || !a.folders.is_empty());
        for f in &left_in_place {
            let toc = crate::toc::read_folder(&addons.join(f), t.installation.flavour)
                .ok()
                .flatten();
            let name = toc
                .as_ref()
                .and_then(|x| x.toc.title.clone())
                .unwrap_or_else(|| f.clone());
            let lone = AddonEntry {
                id: next.unique_id(&name),
                name,
                source: None,
                source_id: String::new(),
                installed_version: toc
                    .as_ref()
                    .and_then(|x| x.toc.version.clone())
                    .unwrap_or_default(),
                installed_at: None,
                folders: vec![f.clone()],
                pinned: false,
                disabled: false,
                skipped_version: String::new(),
                channel: crate::sources::Channel::Stable,
                author: toc.as_ref().and_then(|x| x.toc.author.clone()),
                flavour_mismatch: toc.as_ref().is_some_and(|x| !x.flavour_match),
                ids: Default::default(),
            };
            next.addons.push(lone);
        }
        next.addons.sort_by_key(|a| a.name.to_ascii_lowercase());
        if let Err(e) = next.save(t.state_path) {
            for f in &new_folders {
                let _ = std::fs::remove_dir_all(addons.join(f));
            }
            for f in &old_folders {
                let _ = std::fs::rename(swap.join("old").join(f), addons.join(f));
            }
            if kept_new {
                self.forget(&bdir, version);
            }
            drop_swap(&swap);
            return Err(e);
        }
        *t.state = next;
        let _ = std::fs::remove_dir_all(&swap);
        if let Some(parent) = swap.parent() {
            let _ = std::fs::remove_dir(parent); // only if empty
        }
        Ok(entry)
    }

    fn swap(
        addons: &Path,
        staging: &Path,
        swap: &Path,
        old_folders: &[String],
        new_folders: &[String],
    ) -> Result<()> {
        let old_aside = swap.join("old");
        let new_ready = swap.join("new");
        // Say what is about to move, so a crash part-way can be undone.
        write_manifest(swap, old_folders, new_folders)?;
        // Bring the new folders onto the AddOns volume first (may be a copy).
        for f in new_folders {
            archive::move_dir(&staging.join(f), &new_ready.join(f))?;
        }
        let mut moved_old: Vec<&String> = Vec::new();
        let mut placed: Vec<&String> = Vec::new();
        let restore = |moved_old: &[&String], placed: &[&String]| {
            for f in placed {
                let _ = std::fs::remove_dir_all(addons.join(f));
            }
            for f in moved_old {
                let _ = std::fs::rename(old_aside.join(f), addons.join(f));
            }
        };
        for f in old_folders {
            if let Err(e) = std::fs::create_dir_all(&old_aside)
                .and_then(|_| std::fs::rename(addons.join(f), old_aside.join(f)))
            {
                restore(&moved_old, &placed);
                return Err(in_use("move aside", addons.join(f), e));
            }
            moved_old.push(f);
        }
        for f in new_folders {
            if let Err(e) = std::fs::rename(new_ready.join(f), addons.join(f)) {
                restore(&moved_old, &placed);
                return Err(Error::io("place", addons.join(f), e));
            }
            placed.push(f);
        }
        Ok(())
    }

    fn ensure_backup(
        &self,
        bdir: &Path,
        addons: &Path,
        version: &str,
        folders: &[String],
        incoming: Option<&str>,
    ) -> Result<()> {
        let mut idx = Self::read_index(bdir);
        // Skip only when a kept copy of this version matches what is on disk
        // now: folders edited by hand (or swapped for a different build with
        // the same version) get a backup of their own.
        let fp = archive::fingerprint(addons, folders);
        if idx.kept.iter().any(|k| {
            k.version == version
                && k.fingerprint.as_deref() == Some(fp.as_str())
                && bdir.join(&k.file).exists()
        }) {
            return Ok(());
        }
        // The copy on disk has the version about to be installed (an adopted
        // addon identified at the version it already has, or a reinstall
        // over edits): the incoming archive takes that version's name, so
        // this copy is kept under its own, and rollback can pick it.
        let clashes =
            incoming.is_some_and(|v| sanitize(v).eq_ignore_ascii_case(&sanitize(version)));
        let version = if clashes {
            format!("{version}-local")
        } else {
            version.to_string()
        };
        let base = sanitize(if version.is_empty() {
            "unknown"
        } else {
            &version
        });
        let plain = format!("{base}.zip");
        let file = if bdir.join(&plain).exists() {
            format!("{base}-local-{}.zip", Utc::now().format("%Y%m%d%H%M%S%3f"))
        } else {
            plain
        };
        archive::zip_folders(addons, folders, &bdir.join(&file))?;
        idx.kept.push(Kept {
            version,
            file,
            saved_at: Utc::now(),
            folders: folders.to_vec(),
            installed: false,
            fingerprint: Some(fp),
        });
        idx.kept.sort_by_key(|a| std::cmp::Reverse(a.saved_at));
        Self::write_index(bdir, &idx)
    }

    /// Keep `zip` as the archive of `version`. Returns true when this
    /// version was not kept before (so a failed swap can [`Self::forget`] it).
    fn keep_archive(
        &self,
        bdir: &Path,
        zip: &Path,
        version: &str,
        folders: &[String],
    ) -> Result<bool> {
        std::fs::create_dir_all(bdir).ctx("create", bdir)?;
        let mut idx = Self::read_index(bdir);
        let file = format!("{}.zip", sanitize(version));
        let dest = bdir.join(&file);
        let new = !idx.kept.iter().any(|k| k.file == file);
        if !same_file(zip, &dest) {
            std::fs::copy(zip, &dest).ctx("keep", &dest)?;
        }
        idx.kept.retain(|k| k.file != file);
        idx.kept.push(Kept {
            version: version.to_string(),
            file,
            saved_at: Utc::now(),
            folders: folders.to_vec(),
            installed: true,
            fingerprint: None,
        });
        // Prune: the installed version plus `keep` previous ones.
        idx.kept.sort_by_key(|a| std::cmp::Reverse(a.saved_at));
        while idx.kept.len() > self.keep + 1 {
            if let Some(k) = idx.kept.pop() {
                let _ = std::fs::remove_file(bdir.join(&k.file));
            }
        }
        Self::write_index(bdir, &idx)?;
        Ok(new)
    }

    /// Drop a kept archive (a swap that failed after it was kept).
    fn forget(&self, bdir: &Path, version: &str) {
        let mut idx = Self::read_index(bdir);
        let file = format!("{}.zip", sanitize(version));
        idx.kept.retain(|k| k.file != file);
        let _ = std::fs::remove_file(bdir.join(&file));
        let _ = Self::write_index(bdir, &idx);
    }

    /// Record what the installed folders look like, for [`Self::ensure_backup`].
    fn set_fingerprint(&self, bdir: &Path, version: &str, fp: String) {
        let mut idx = Self::read_index(bdir);
        let file = format!("{}.zip", sanitize(version));
        if let Some(k) = idx.kept.iter_mut().find(|k| k.file == file) {
            k.fingerprint = Some(fp);
            let _ = Self::write_index(bdir, &idx);
        }
    }

    /// Undo whatever a crash or power cut interrupted in this installation:
    /// an update half swapped is put back to the version `addons.toml`
    /// records, and folders a removal had moved aside are returned. Only
    /// touches `Interface/.nexforge-swap` and the folders its manifests name.
    /// Call with the state lock held. Returns the folders put back.
    pub fn recover(&self, installation: &Installation) -> Vec<String> {
        self.recover_dir(&installation.addons_dir())
    }

    fn recover_dir(&self, addons: &Path) -> Vec<String> {
        let root = swap_dir(addons, "x");
        let Some(root) = root.parent().map(Path::to_path_buf) else {
            return vec![];
        };
        let Ok(ops) = std::fs::read_dir(&root) else {
            return vec![];
        };
        let mut restored = Vec::new();
        for op in ops.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            let aside = op.join("old");
            let manifest: Option<SwapManifest> = std::fs::read_to_string(op.join(MANIFEST))
                .ok()
                .and_then(|t| toml::from_str(&t).ok());
            let has = |list: &[String], f: &str| list.iter().any(|x| x.eq_ignore_ascii_case(f));
            if let Some(m) = &manifest {
                // Folders the interrupted update had already placed go; the
                // old ones come back below. A folder only the new version
                // has was checked absent before the swap, so it is ours.
                for f in m.new.iter().filter(|f| crate::state::valid_folder_name(f)) {
                    let placed = addons.join(f);
                    let ours = !has(&m.old, f) || aside.join(f).is_dir();
                    if ours && placed.is_dir() && !archive::is_link(&placed) {
                        let _ = std::fs::remove_dir_all(&placed);
                    }
                }
            }
            let mut left = false;
            if let Ok(rd) = std::fs::read_dir(&aside) {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    let back = addons.join(&name);
                    if !crate::state::valid_folder_name(&name) || back.exists() {
                        left = true;
                        continue;
                    }
                    if std::fs::rename(e.path(), &back).is_ok() {
                        restored.push(name);
                    } else {
                        left = true;
                    }
                }
            }
            if !left {
                let _ = std::fs::remove_dir_all(&op);
            }
        }
        let _ = std::fs::remove_dir(&root); // only if empty
        restored
    }

    /// Restore a kept version (default: the newest one that is not installed).
    /// Returns `(from, to)`. The version rolled back from is marked skipped.
    pub fn rollback(
        &self,
        t: &mut Target<'_>,
        id: &str,
        to: Option<&str>,
    ) -> Result<(String, String)> {
        let entry = t
            .state
            .get(id)
            .cloned()
            .ok_or_else(|| Error::UnknownAddon(id.into()))?;
        let bdir = self.backup_dir(t, &entry.id);
        let kept = self.kept_versions(t, &entry.id);
        let pick = match to {
            Some(v) => kept.iter().find(|k| k.version == v).ok_or_else(|| {
                Error::Other(format!(
                    "Version {v} of {} is not kept. Kept: {}.",
                    entry.name,
                    kept.iter()
                        .map(|k| k.version.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })?,
            None => kept
                .iter()
                .find(|k| k.version != entry.installed_version)
                .ok_or_else(|| Error::NoBackup(entry.name.clone()))?,
        }
        .clone();
        let from = entry.installed_version.clone();
        let mut e = self.apply_archive(t, entry, &bdir.join(&pick.file), &pick.version)?;
        if from != pick.version {
            e.skipped_version = from.clone();
            if let Some(slot) = t.state.get_mut(&e.id) {
                slot.skipped_version = from.clone();
            }
            t.state.save(t.state_path)?;
        }
        Ok((from, pick.version))
    }

    /// Remove an addon's folders (kept as a backup first) and its entry.
    pub fn remove(&self, t: &mut Target<'_>, id: &str) -> Result<AddonEntry> {
        let entry = t
            .state
            .get(id)
            .cloned()
            .ok_or_else(|| Error::UnknownAddon(id.into()))?;
        let addons = t.addons_dir();
        self.recover_dir(&addons);
        // A disabled addon's folders are in its holding folder, not AddOns.
        let home = if entry.disabled {
            disabled_dir(&addons, &entry.id)
        } else {
            addons.clone()
        };
        let present: Vec<String> = entry
            .folders
            .iter()
            .filter(|f| home.join(f).is_dir())
            .cloned()
            .collect();
        if let Some(f) = present.iter().find(|f| archive::is_link(&home.join(f))) {
            return Err(link_error(f));
        }
        let bdir = self.backup_dir(t, &entry.id);
        if !present.is_empty() {
            self.ensure_backup(&bdir, &home, &entry.installed_version, &present, None)?;
        }
        // Move every folder aside first: if one is locked (the game is
        // running), the ones already moved go back and nothing changes.
        let swap = swap_dir(&addons, &uuid::Uuid::new_v4().to_string());
        let aside = swap.join("old");
        write_manifest(&swap, &present, &[])?;
        let mut moved: Vec<&String> = Vec::new();
        let undo = |moved: &[&String]| {
            for f in moved {
                let _ = std::fs::rename(aside.join(f), home.join(f));
            }
            let _ = std::fs::remove_dir_all(&swap);
        };
        for f in &present {
            if let Err(e) = std::fs::create_dir_all(&aside)
                .and_then(|_| std::fs::rename(home.join(f), aside.join(f)))
            {
                undo(&moved);
                return Err(in_use("remove", home.join(f), e));
            }
            moved.push(f);
        }
        // Remember the entry so the removal can be undone (see `restore`),
        // then forget it; only after both are saved do the folders go.
        let remembered = (|| -> Result<()> {
            std::fs::create_dir_all(&bdir).ctx("create", &bdir)?;
            let body = toml::to_string_pretty(&entry).map_err(|e| Error::Other(e.to_string()))?;
            let p = bdir.join(REMOVED_FILE);
            std::fs::write(&p, body).ctx("write", &p)?;
            let mut next = t.state.clone();
            next.addons
                .retain(|a| !a.id.eq_ignore_ascii_case(&entry.id));
            next.save(t.state_path)?;
            *t.state = next;
            Ok(())
        })();
        if let Err(e) = remembered {
            undo(&moved);
            let _ = std::fs::remove_file(bdir.join(REMOVED_FILE));
            return Err(e);
        }
        let _ = std::fs::remove_dir_all(&swap);
        if let Some(parent) = swap.parent() {
            let _ = std::fs::remove_dir(parent); // only if empty
        }
        if entry.disabled {
            tidy_disabled(&home);
        }
        // A removed addon keeps only the copy that puts it back.
        let mut idx = Self::read_index(&bdir);
        idx.kept.sort_by_key(|a| std::cmp::Reverse(a.saved_at));
        if let Some(last) = idx
            .kept
            .iter()
            .find(|k| k.version == entry.installed_version)
            .cloned()
        {
            for k in idx.kept.iter().filter(|k| k.file != last.file) {
                let _ = std::fs::remove_file(bdir.join(&k.file));
            }
            idx.kept = vec![last];
            let _ = Self::write_index(&bdir, &idx);
        }
        Ok(entry)
    }

    /// Undo [`Engine::remove`]: put the addon back from its kept archive,
    /// with its entry as it was (source, pin, skipped version).
    pub fn restore(&self, t: &mut Target<'_>, id: &str) -> Result<AddonEntry> {
        let bdir = self.backup_dir(t, id);
        let p = bdir.join(REMOVED_FILE);
        let text = std::fs::read_to_string(&p).map_err(|_| Error::NoBackup(id.to_string()))?;
        let entry: AddonEntry = toml::from_str(&text).map_err(|e| Error::BadStateFile {
            path: p.clone(),
            message: e.message().to_string(),
        })?;
        if t.state.get(&entry.id).is_some() {
            return Err(Error::Other(format!(
                "{} is already installed.",
                entry.name
            )));
        }
        let kept = self
            .kept_versions(t, &entry.id)
            .into_iter()
            .find(|k| k.version == entry.installed_version)
            .ok_or_else(|| Error::NoBackup(entry.name.clone()))?;
        let (pinned, skipped) = (entry.pinned, entry.skipped_version.clone());
        let was_disabled = entry.disabled;
        let mut back = self.apply_archive(t, entry, &bdir.join(&kept.file), &kept.version)?;
        back.pinned = pinned;
        back.skipped_version = skipped;
        if let Some(slot) = t.state.get_mut(&back.id) {
            slot.pinned = back.pinned;
            slot.skipped_version = back.skipped_version.clone();
        }
        t.state.save(t.state_path)?;
        let _ = std::fs::remove_file(&p);
        if was_disabled {
            back = self.disable(t, &back.id)?;
        }
        Ok(back)
    }

    /// Turn an addon off without removing it: its folders move out of AddOns
    /// to `Interface/AddOns-Disabled/<id>`, where the game does not load
    /// them. Nothing is deleted; [`Engine::enable`] moves them back.
    pub fn disable(&self, t: &mut Target<'_>, id: &str) -> Result<AddonEntry> {
        let mut entry = t
            .state
            .get(id)
            .cloned()
            .ok_or_else(|| Error::UnknownAddon(id.into()))?;
        if entry.disabled {
            return Ok(entry);
        }
        let addons = t.addons_dir();
        self.recover_dir(&addons);
        let present: Vec<String> = entry
            .folders
            .iter()
            .filter(|f| addons.join(f).is_dir())
            .cloned()
            .collect();
        if present.is_empty() {
            return Err(Error::Other(format!(
                "{} has no folders in AddOns to disable.",
                entry.name
            )));
        }
        if let Some(f) = present.iter().find(|f| archive::is_link(&addons.join(f))) {
            return Err(link_error(f));
        }
        let home = disabled_dir(&addons, &entry.id);
        if let Some(f) = present.iter().find(|f| home.join(f).exists()) {
            return Err(Error::Other(format!(
                "{} already exists. Move it somewhere else, then try again.",
                home.join(f).display()
            )));
        }
        // The list first: if this stops half-way, the addon reads as
        // disabled and Enable puts back whatever had moved.
        let before = t.state.clone();
        entry.disabled = true;
        *t.state.require_mut(id)? = entry.clone();
        if let Err(e) = t.state.save(t.state_path) {
            *t.state = before;
            return Err(e);
        }
        let mut moved: Vec<&String> = Vec::new();
        for f in &present {
            if let Err(e) = std::fs::create_dir_all(&home)
                .and_then(|_| std::fs::rename(addons.join(f), home.join(f)))
            {
                // One is locked (the game is running): the rest go back.
                for m in &moved {
                    let _ = std::fs::rename(home.join(m), addons.join(m));
                }
                tidy_disabled(&home);
                *t.state = before;
                let _ = t.state.save(t.state_path);
                return Err(in_use("disable", addons.join(f), e));
            }
            moved.push(f);
        }
        Ok(entry)
    }

    /// Undo [`Engine::disable`]: move the addon's folders back into AddOns.
    pub fn enable(&self, t: &mut Target<'_>, id: &str) -> Result<AddonEntry> {
        let mut entry = t
            .state
            .get(id)
            .cloned()
            .ok_or_else(|| Error::UnknownAddon(id.into()))?;
        if !entry.disabled {
            return Ok(entry);
        }
        let addons = t.addons_dir();
        self.recover_dir(&addons);
        let home = disabled_dir(&addons, &entry.id);
        // Folders already back in AddOns (an interrupted disable) stay put.
        let waiting: Vec<String> = entry
            .folders
            .iter()
            .filter(|f| home.join(f).is_dir())
            .cloned()
            .collect();
        // Another addon may have taken a folder name meanwhile.
        for f in &waiting {
            if addons.join(f).exists() {
                return Err(match t.state.owner_of(f) {
                    Some(o) => Error::Other(format!(
                        "{} uses the {f} folder too. Disable or remove {} first.",
                        o.name, o.name
                    )),
                    None => Error::Other(format!(
                        "A {f} folder is already in AddOns. Move it out, then try again."
                    )),
                });
            }
        }
        let back = |moved: &[&String]| {
            for m in moved {
                let _ = std::fs::rename(addons.join(m), home.join(m));
            }
        };
        let mut moved: Vec<&String> = Vec::new();
        for f in &waiting {
            if let Err(e) = std::fs::rename(home.join(f), addons.join(f)) {
                back(&moved);
                return Err(Error::io("enable", home.join(f), e));
            }
            moved.push(f);
        }
        let before = t.state.clone();
        entry.disabled = false;
        *t.state.require_mut(id)? = entry.clone();
        if let Err(e) = t.state.save(t.state_path) {
            *t.state = before;
            back(&moved);
            return Err(e);
        }
        tidy_disabled(&home);
        Ok(entry)
    }
}

const REMOVED_FILE: &str = "removed.toml";

/// Clear the swap area after everything was put back, so a later run has
/// nothing to act on. A folder that could not be moved back is still in
/// there: it stays, and recovery returns it.
fn drop_swap(swap: &Path) {
    let stranded = std::fs::read_dir(swap.join("old"))
        .map(|mut d| d.next().is_some())
        .unwrap_or(false);
    if !stranded {
        let _ = std::fs::remove_dir_all(swap);
        if let Some(parent) = swap.parent() {
            let _ = std::fs::remove_dir(parent); // only if empty
        }
    }
}

fn write_manifest(swap: &Path, old: &[String], new: &[String]) -> Result<()> {
    std::fs::create_dir_all(swap).ctx("create", swap)?;
    let m = SwapManifest {
        old: old.to_vec(),
        new: new.to_vec(),
    };
    let body = toml::to_string(&m).map_err(|e| Error::Other(e.to_string()))?;
    let p = swap.join(MANIFEST);
    std::fs::write(&p, body).ctx("write", &p)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Main folder first (the one whose name is a prefix of the others), then the rest.
fn order_folders(mut folders: Vec<String>, name: &str) -> Vec<String> {
    folders.sort_by_key(|f| f.to_ascii_lowercase());
    let main = folders
        .iter()
        .position(|f| f.eq_ignore_ascii_case(name))
        .or_else(|| {
            folders.iter().position(|f| {
                let l = f.to_ascii_lowercase();
                folders
                    .iter()
                    .all(|o| o.to_ascii_lowercase().starts_with(&l))
            })
        });
    if let Some(i) = main {
        let m = folders.remove(i);
        folders.insert(0, m);
    }
    folders
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::tests::make_zip;
    use crate::flavour::Flavour;
    use crate::net::FixtureFetch;
    use crate::sources::{Channel, SourceId};
    use crate::state::KnownIds;

    struct Env {
        _dir: tempfile::TempDir,
        inst: Installation,
        state_path: PathBuf,
        engine: Engine,
        zips: PathBuf,
    }

    fn env() -> Env {
        let dir = tempfile::tempdir().unwrap();
        let client = dir.path().join("_forever_");
        std::fs::create_dir_all(client.join("Interface/AddOns/SomeoneElse")).unwrap();
        let inst = Installation {
            id: "forever".into(),
            flavour: Flavour::Forever,
            path: client,
        };
        let zips = dir.path().join("zips");
        std::fs::create_dir_all(&zips).unwrap();
        let engine = Engine::new(
            Arc::new(FixtureFetch::new()),
            AppPaths::at(dir.path().join("data")),
            2,
        );
        Env {
            state_path: inst.state_file(),
            inst,
            engine,
            zips,
            _dir: dir,
        }
    }

    fn entry() -> AddonEntry {
        AddonEntry {
            id: "foo".into(),
            name: "Foo".into(),
            source: Some(SourceId::Github),
            source_id: "o/foo".into(),
            installed_version: String::new(),
            installed_at: None,
            folders: vec![],
            pinned: false,
            disabled: false,
            skipped_version: String::new(),
            channel: Channel::Stable,
            author: None,
            flavour_mismatch: false,
            ids: KnownIds::default(),
        }
    }

    fn zip(env: &Env, v: &str, extra_folder: bool) -> PathBuf {
        let p = env.zips.join(format!("foo-{v}.zip"));
        let toc = format!("## Title: Foo\n## Version: {v}\n");
        let mut files = vec![("Foo/Foo.toc", toc.as_str()), ("Foo/core.lua", v)];
        if extra_folder {
            files.push(("Foo_Extra/Foo_Extra.toc", "## Title: x"));
        }
        make_zip(&p, &files);
        p
    }

    #[test]
    fn install_update_rollback_remove() {
        let env = env();
        let mut state = AddonsFile::new(Flavour::Forever);
        let addons = env.inst.addons_dir();
        let mut t = Target {
            installation: &env.inst,
            state: &mut state,
            state_path: &env.state_path,
        };

        let e = env
            .engine
            .apply_archive(&mut t, entry(), &zip(&env, "1.0", true), "1.0")
            .unwrap();
        assert_eq!(e.folders, vec!["Foo", "Foo_Extra"]);
        assert!(addons.join("Foo_Extra/Foo_Extra.toc").exists());

        env.engine
            .apply_archive(&mut t, e, &zip(&env, "2.0", false), "2.0")
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(addons.join("Foo/core.lua")).unwrap(),
            "2.0"
        );
        assert!(
            !addons.join("Foo_Extra").exists(),
            "folders the new version dropped are gone"
        );
        assert!(
            addons.join("SomeoneElse").exists(),
            "other folders untouched"
        );
        assert!(
            !addons.parent().unwrap().join(".nexforge-swap").exists(),
            "swap dir cleaned"
        );

        let (from, to) = env.engine.rollback(&mut t, "foo", None).unwrap();
        assert_eq!((from.as_str(), to.as_str()), ("2.0", "1.0"));
        assert_eq!(
            std::fs::read_to_string(addons.join("Foo/core.lua")).unwrap(),
            "1.0"
        );
        assert!(addons.join("Foo_Extra").exists());
        assert_eq!(t.state.get("foo").unwrap().skipped_version, "2.0");

        // On disk state matches.
        let saved = AddonsFile::load_or_new(&env.state_path, Flavour::Forever).unwrap();
        assert_eq!(saved.get("foo").unwrap().installed_version, "1.0");

        // Pruning keeps installed + 2.
        for v in ["3.0", "4.0", "5.0"] {
            let e = t.state.get("foo").unwrap().clone();
            env.engine
                .apply_archive(&mut t, e, &zip(&env, v, false), v)
                .unwrap();
        }
        let kept: Vec<String> = env
            .engine
            .kept_versions(&t, "foo")
            .into_iter()
            .map(|k| k.version)
            .collect();
        assert_eq!(kept, vec!["5.0", "4.0", "3.0"]);

        t.state.require_mut("foo").unwrap().pinned = true;
        env.engine.remove(&mut t, "foo").unwrap();
        assert!(!addons.join("Foo").exists());
        assert!(t.state.get("foo").is_none());
        assert_eq!(
            env.engine.kept_versions(&t, "foo").len(),
            1,
            "a removed addon keeps only its last version"
        );

        // Undo the removal: folders and entry come back as they were.
        let back = env.engine.restore(&mut t, "foo").unwrap();
        assert_eq!(back.installed_version, "5.0");
        assert!(back.pinned, "pin survives remove + restore");
        assert_eq!(
            std::fs::read_to_string(addons.join("Foo/core.lua")).unwrap(),
            "5.0"
        );
        assert!(matches!(
            env.engine.restore(&mut t, "foo"),
            Err(Error::NoBackup(_)) | Err(Error::Other(_))
        ));
    }

    #[test]
    fn refuses_foreign_folders() {
        let env = env();
        let mut state = AddonsFile::new(Flavour::Forever);
        let mut t = Target {
            installation: &env.inst,
            state: &mut state,
            state_path: &env.state_path,
        };
        let p = env.zips.join("x.zip");
        make_zip(&p, &[("SomeoneElse/SomeoneElse.toc", "## Title: x")]);
        let err = env
            .engine
            .apply_archive(&mut t, entry(), &p, "1")
            .unwrap_err();
        assert!(matches!(err, Error::FolderUnmanaged(_)), "{err}");

        let mut other = entry();
        other.id = "other".into();
        other.name = "Other".into();
        other.folders = vec!["Foo".into()];
        t.state.addons.push(other);
        let err = env
            .engine
            .apply_archive(&mut t, entry(), &zip(&env, "1", false), "1")
            .unwrap_err();
        assert!(matches!(err, Error::FolderOwned { .. }), "{err}");
        assert!(!env.inst.addons_dir().join("Foo").exists());
    }

    #[test]
    fn absorbs_unmatched_folders() {
        let env = env();
        let addons = env.inst.addons_dir();
        for f in ["Foo", "Foo_Extra"] {
            std::fs::create_dir_all(addons.join(f)).unwrap();
            std::fs::write(addons.join(f).join(format!("{f}.toc")), "## Title: old").unwrap();
        }
        let mut state = AddonsFile::new(Flavour::Forever);
        let mut foo = entry();
        foo.installed_version = "0.9".into();
        foo.folders = vec!["Foo".into()];
        state.addons.push(foo.clone());
        let mut extra = entry();
        extra.id = "foo-extra".into();
        extra.name = "Foo Extra".into();
        extra.source = None;
        extra.source_id = String::new();
        extra.folders = vec!["Foo_Extra".into()];
        state.addons.push(extra);
        let mut t = Target {
            installation: &env.inst,
            state: &mut state,
            state_path: &env.state_path,
        };
        let e = env
            .engine
            .apply_archive(&mut t, foo, &zip(&env, "1.0", true), "1.0")
            .unwrap();
        assert_eq!(e.folders, vec!["Foo", "Foo_Extra"]);
        assert!(
            t.state.get("foo-extra").is_none(),
            "emptied unmatched entry is dropped"
        );
        // The adopted 0.9 folders were kept and can be restored.
        let (_, to) = env.engine.rollback(&mut t, "foo", None).unwrap();
        assert_eq!(to, "0.9");
        assert_eq!(
            std::fs::read_to_string(addons.join("Foo_Extra/Foo_Extra.toc")).unwrap(),
            "## Title: old"
        );
    }

    #[test]
    fn keeps_adopted_folders_the_new_version_does_not_ship() {
        let env = env();
        let addons = env.inst.addons_dir();
        // Reconcile grouped a voice pack into the addon (it declares X-Part-Of).
        for (f, title) in [("Foo", "old"), ("FooVoicePack", "Foo Voice Pack")] {
            std::fs::create_dir_all(addons.join(f)).unwrap();
            std::fs::write(
                addons.join(f).join(format!("{f}.toc")),
                format!("## Title: {title}\n## Version: 0.9\n"),
            )
            .unwrap();
        }
        let mut state = AddonsFile::new(Flavour::Forever);
        let mut foo = entry();
        foo.installed_version = "0.9".into();
        foo.folders = vec!["Foo".into(), "FooVoicePack".into()];
        state.addons.push(foo.clone());
        let mut t = Target {
            installation: &env.inst,
            state: &mut state,
            state_path: &env.state_path,
        };
        let e = env
            .engine
            .apply_archive(&mut t, foo, &zip(&env, "1.0", false), "1.0")
            .unwrap();
        assert_eq!(e.folders, vec!["Foo"]);
        assert!(
            addons.join("FooVoicePack/FooVoicePack.toc").exists(),
            "an adopted folder the update does not ship must not be deleted"
        );
        let lone = t.state.owner_of("FooVoicePack").unwrap();
        assert_eq!(lone.name, "Foo Voice Pack");
        assert!(!lone.is_managed());
    }

    #[tokio::test]
    async fn checksum_mismatch_is_rejected() {
        let env = env();
        let fx = FixtureFetch::new();
        let z = zip(&env, "1.0", false);
        fx.route_file("https://github.com/o/foo/releases/download/1.0/foo.zip", &z);
        let engine = Engine::new(Arc::new(fx), AppPaths::at(env.zips.join("d")), 3);
        let mut state = AddonsFile::new(Flavour::Forever);
        let mut t = Target {
            installation: &env.inst,
            state: &mut state,
            state_path: &env.state_path,
        };
        let mut rel = Release {
            version: "1.0".into(),
            download_url: "https://github.com/o/foo/releases/download/1.0/foo.zip".into(),
            file_name: None,
            published_at: None,
            size: None,
            channel: Channel::Stable,
            flavours: vec![Flavour::Forever],
            changelog: None,
            sha256: Some("00".repeat(32)),
            md5: None,
            file_id: None,
        };
        let err = engine
            .install(&mut t, entry(), &rel, &|_, _| {})
            .await
            .unwrap_err();
        assert!(matches!(err, Error::ChecksumMismatch));
        rel.sha256 = Some(archive::sha256_file(&z).unwrap());
        engine
            .install(&mut t, entry(), &rel, &|_, _| {})
            .await
            .unwrap();
        assert!(env.inst.addons_dir().join("Foo/Foo.toc").exists());
    }

    fn target<'a>(env: &'a Env, state: &'a mut AddonsFile) -> Target<'a> {
        Target {
            installation: &env.inst,
            state,
            state_path: &env.state_path,
        }
    }

    #[test]
    fn keep_zero_still_keeps_the_previous_version() {
        let mut env = env();
        env.engine = Engine::new(
            Arc::new(FixtureFetch::new()),
            AppPaths::at(env.zips.join("data0")),
            0,
        );
        let mut state = AddonsFile::new(Flavour::Forever);
        let mut t = target(&env, &mut state);
        env.engine
            .apply_archive(&mut t, entry(), &zip(&env, "1.0", false), "1.0")
            .unwrap();
        let e = t.state.get("foo").unwrap().clone();
        env.engine
            .apply_archive(&mut t, e, &zip(&env, "2.0", false), "2.0")
            .unwrap();
        let (_, to) = env.engine.rollback(&mut t, "foo", None).unwrap();
        assert_eq!(to, "1.0");
    }

    #[test]
    fn hand_edited_folders_get_their_own_backup() {
        let env = env();
        let addons = env.inst.addons_dir();
        let mut state = AddonsFile::new(Flavour::Forever);
        let mut t = target(&env, &mut state);
        env.engine
            .apply_archive(&mut t, entry(), &zip(&env, "1.0", false), "1.0")
            .unwrap();
        // The player edits the installed copy, then updates.
        std::fs::write(addons.join("Foo/core.lua"), "edited").unwrap();
        let e = t.state.get("foo").unwrap().clone();
        env.engine
            .apply_archive(&mut t, e, &zip(&env, "2.0", false), "2.0")
            .unwrap();
        let kept = env.engine.kept_versions(&t, "foo");
        assert!(
            kept.iter().any(|k| k.file.starts_with("1.0-local-")),
            "the edited 1.0 is kept apart from the pristine one: {kept:?}"
        );
        env.engine.rollback(&mut t, "foo", None).unwrap();
        assert_eq!(
            std::fs::read_to_string(addons.join("Foo/core.lua")).unwrap(),
            "edited",
            "rolling back restores the player's edits"
        );
    }

    #[test]
    fn the_players_copy_survives_an_install_of_the_same_version() {
        let env = env();
        let addons = env.inst.addons_dir();
        // Adopted by hand: an entry with no source, at version 1.0.
        std::fs::create_dir_all(addons.join("Foo")).unwrap();
        std::fs::write(
            addons.join("Foo/Foo.toc"),
            "## Title: Foo
## Version: 1.0
",
        )
        .unwrap();
        std::fs::write(addons.join("Foo/core.lua"), "mine").unwrap();
        let mut state = AddonsFile::new(Flavour::Forever);
        let mut adopted = entry();
        adopted.source = None;
        adopted.source_id = String::new();
        adopted.installed_version = "1.0".into();
        adopted.folders = vec!["Foo".into()];
        state.addons.push(adopted);
        let mut t = target(&env, &mut state);

        // Its source is identified; the latest release is also 1.0.
        env.engine
            .apply_archive(&mut t, entry(), &zip(&env, "1.0", false), "1.0")
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(addons.join("Foo/core.lua")).unwrap(),
            "1.0"
        );
        let (_, to) = env.engine.rollback(&mut t, "foo", None).unwrap();
        assert_eq!(to, "1.0-local");
        assert_eq!(
            std::fs::read_to_string(addons.join("Foo/core.lua")).unwrap(),
            "mine",
            "rolling back restores the copy the player had"
        );
    }

    #[test]
    fn a_pinned_hand_installed_folder_is_not_taken_over() {
        let env = env();
        let addons = env.inst.addons_dir();
        std::fs::create_dir_all(addons.join("Foo_Extra")).unwrap();
        std::fs::write(addons.join("Foo_Extra/keep.lua"), "mine").unwrap();
        let mut state = AddonsFile::new(Flavour::Forever);
        let mut lib = entry();
        lib.id = "foo-extra".into();
        lib.name = "Foo Extra".into();
        lib.source = None;
        lib.source_id = String::new();
        lib.folders = vec!["Foo_Extra".into()];
        lib.pinned = true;
        state.addons.push(lib);
        let mut t = target(&env, &mut state);
        let r = env
            .engine
            .apply_archive(&mut t, entry(), &zip(&env, "1.0", true), "1.0");
        assert!(matches!(r, Err(Error::FolderOwned { .. })), "{r:?}");
        assert_eq!(
            std::fs::read_to_string(addons.join("Foo_Extra/keep.lua")).unwrap(),
            "mine"
        );
    }

    #[test]
    fn a_list_that_cannot_be_saved_leaves_the_old_version_in_place() {
        let env = env();
        let addons = env.inst.addons_dir();
        let mut state = AddonsFile::new(Flavour::Forever);
        let mut t = target(&env, &mut state);
        env.engine
            .apply_archive(&mut t, entry(), &zip(&env, "1.0", false), "1.0")
            .unwrap();
        // addons.toml cannot be replaced: a folder sits where it goes.
        std::fs::remove_file(&env.state_path).unwrap();
        std::fs::create_dir_all(env.state_path.join("x")).unwrap();
        let e = t.state.get("foo").unwrap().clone();
        let r = env
            .engine
            .apply_archive(&mut t, e, &zip(&env, "2.0", true), "2.0");
        assert!(r.is_err());
        assert_eq!(
            std::fs::read_to_string(addons.join("Foo/core.lua")).unwrap(),
            "1.0"
        );
        assert!(!addons.join("Foo_Extra").exists());
        assert_eq!(t.state.get("foo").unwrap().installed_version, "1.0");
        assert!(!addons.parent().unwrap().join(".nexforge-swap").exists());
    }

    #[test]
    fn an_interrupted_swap_is_put_back() {
        let env = env();
        let addons = env.inst.addons_dir();
        // A crash mid-update: old Foo moved aside, new Foo and Foo_Extra placed.
        let op = swap_dir(&addons, "op1");
        std::fs::create_dir_all(op.join("old/Foo")).unwrap();
        std::fs::write(op.join("old/Foo/core.lua"), "old").unwrap();
        write_manifest(&op, &["Foo".into()], &["Foo".into(), "Foo_Extra".into()]).unwrap();
        for f in ["Foo", "Foo_Extra"] {
            std::fs::create_dir_all(addons.join(f)).unwrap();
            std::fs::write(addons.join(f).join("core.lua"), "new").unwrap();
        }

        assert_eq!(env.engine.recover(&env.inst), vec!["Foo"]);
        assert_eq!(
            std::fs::read_to_string(addons.join("Foo/core.lua")).unwrap(),
            "old"
        );
        assert!(
            !addons.join("Foo_Extra").exists(),
            "half-placed folder gone"
        );
        assert!(addons.join("SomeoneElse").exists(), "others untouched");
        assert!(!op.parent().unwrap().exists(), "swap area cleaned");
        assert!(env.engine.recover(&env.inst).is_empty(), "nothing twice");
    }

    #[test]
    fn disable_and_enable_move_the_folders_and_keep_everything() {
        let env = env();
        let mut state = AddonsFile::new(Flavour::Forever);
        let addons = env.inst.addons_dir();
        let held = addons.parent().unwrap().join("AddOns-Disabled");
        let mut t = Target {
            installation: &env.inst,
            state: &mut state,
            state_path: &env.state_path,
        };
        env.engine
            .apply_archive(&mut t, entry(), &zip(&env, "1.0", true), "1.0")
            .unwrap();
        std::fs::write(addons.join("Foo/mine.lua"), "edited").unwrap();

        let off = env.engine.disable(&mut t, "foo").unwrap();
        assert!(off.disabled);
        assert!(!addons.join("Foo").exists() && !addons.join("Foo_Extra").exists());
        assert!(held.join("foo/Foo/mine.lua").exists(), "nothing is lost");
        assert!(held.join("foo/Foo_Extra").exists());
        let saved = AddonsFile::load_or_new(&env.state_path, Flavour::Forever).unwrap();
        assert!(saved.get("foo").unwrap().disabled);

        // Nothing installs over it while it is off.
        let e = t.state.get("foo").unwrap().clone();
        assert!(matches!(
            env.engine
                .apply_archive(&mut t, e, &zip(&env, "2.0", false), "2.0"),
            Err(Error::Disabled(_))
        ));
        assert!(matches!(
            env.engine.rollback(&mut t, "foo", Some("1.0")),
            Err(Error::Disabled(_))
        ));

        // Another addon may use the same folder meanwhile; Enable then says so.
        let mut other = entry();
        other.id = "bar".into();
        other.name = "Bar".into();
        other.source_id = "o/bar".into();
        env.engine
            .apply_archive(&mut t, other, &zip(&env, "9.0", false), "9.0")
            .unwrap();
        let err = env.engine.enable(&mut t, "foo").unwrap_err().to_string();
        assert!(err.contains("Bar uses the Foo folder"), "{err}");
        assert!(held.join("foo/Foo").exists(), "still waiting");

        // Both can be off at once, and each comes back as it was.
        env.engine.disable(&mut t, "bar").unwrap();
        let on = env.engine.enable(&mut t, "foo").unwrap();
        assert!(!on.disabled);
        assert_eq!(
            std::fs::read_to_string(addons.join("Foo/mine.lua")).unwrap(),
            "edited"
        );
        assert!(addons.join("Foo_Extra").exists());
        assert!(!held.join("foo").exists());
        assert!(held.join("bar/Foo").exists());
        assert!(!t.state.get("foo").unwrap().disabled);
    }

    #[test]
    fn a_disabled_addon_can_be_removed_and_put_back() {
        let env = env();
        let mut state = AddonsFile::new(Flavour::Forever);
        let addons = env.inst.addons_dir();
        let held = addons.parent().unwrap().join("AddOns-Disabled");
        let mut t = Target {
            installation: &env.inst,
            state: &mut state,
            state_path: &env.state_path,
        };
        env.engine
            .apply_archive(&mut t, entry(), &zip(&env, "1.0", false), "1.0")
            .unwrap();
        env.engine.disable(&mut t, "foo").unwrap();
        env.engine.remove(&mut t, "foo").unwrap();
        assert!(t.state.get("foo").is_none());
        assert!(!held.exists(), "holding folder cleaned up");
        assert!(!addons.join("Foo").exists());

        let back = env.engine.restore(&mut t, "foo").unwrap();
        assert!(back.disabled, "back as it was: still off");
        assert!(held.join("foo/Foo/core.lua").exists());
        assert!(!addons.join("Foo").exists());
    }

    #[test]
    fn remove_leaves_nothing_behind() {
        let env = env();
        let addons = env.inst.addons_dir();
        let mut state = AddonsFile::new(Flavour::Forever);
        let mut t = target(&env, &mut state);
        env.engine
            .apply_archive(&mut t, entry(), &zip(&env, "1.0", true), "1.0")
            .unwrap();
        env.engine.remove(&mut t, "foo").unwrap();
        assert!(!addons.join("Foo").exists() && !addons.join("Foo_Extra").exists());
        assert!(!swap_dir(&addons, "x").parent().unwrap().exists());
        let saved = AddonsFile::load_or_new(&env.state_path, Flavour::Forever).unwrap();
        assert!(saved.get("foo").is_none(), "removal is saved");
    }
}
