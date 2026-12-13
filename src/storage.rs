use std::env;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

type Result<T, E = String> = std::result::Result<T, E>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub layout: String,
    pub lighting: Option<String>,
}

pub struct Session {
    pub root: PathBuf,
    pub number: u8,
    pub saved: Profile,
    layout: PathBuf,
    lighting: Option<PathBuf>,
}

fn check_number(number: u8) -> Result<()> {
    if (1..=9).contains(&number) {
        Ok(())
    } else {
        Err("Choose a programmable profile (1–9).".into())
    }
}

fn at<T>(path: &Path, result: io::Result<T>) -> Result<T> {
    result.map_err(|e| format!("{}: {e}", path.display()))
}

fn create_dir(path: &Path) -> Result<()> {
    at(path, DirBuilder::new().mode(0o700).create(path))
}

// Check ancestors first: a regular file under a linked directory is unsafe too.
fn directory(path: &Path, create: bool) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        directory(parent, create)?;
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(format!(
            "{} is not a directory or is a symbolic link",
            path.display()
        )),
        Err(e) if create && e.kind() == io::ErrorKind::NotFound => create_dir(path),
        Err(e) => at(path, Err(e)),
    }
}

fn find(dir: &Path, names: &[&str]) -> Result<Option<PathBuf>> {
    let mut found = None;
    for entry in at(dir, fs::read_dir(dir))? {
        let entry = at(dir, entry)?;
        let name = entry.file_name();
        if names
            .iter()
            .any(|n| name.eq_ignore_ascii_case(std::ffi::OsStr::new(n)))
        {
            if found.is_some() {
                return Err(format!(
                    "Multiple matches for {} in {}",
                    names[0],
                    dir.display()
                ));
            }
            found = Some(entry.path());
        }
    }
    Ok(found)
}

struct Part {
    folders: &'static [&'static str],
    prefix: &'static str,
}

const LAYOUT: Part = Part {
    folders: &["layouts", "layout"],
    prefix: "layout",
};
const LIGHTING: Part = Part {
    folders: &["lighting", "leds", "led"],
    prefix: "led",
};

impl Part {
    fn filename(&self, number: u8) -> String {
        format!("{}{number}.txt", self.prefix)
    }

    fn prepare(&self, root: &Path) -> Result<PathBuf> {
        let dir = find(root, self.folders)?.unwrap_or_else(|| root.join(self.folders[0]));
        directory(&dir, true)?;
        Ok(dir)
    }

    fn locate(&self, root: &Path, number: u8) -> Result<Option<PathBuf>> {
        let Some(dir) = find(root, self.folders)? else {
            return Ok(None);
        };
        directory(&dir, false)?;
        self.existing(&dir, number)
    }

    fn existing(&self, dir: &Path, number: u8) -> Result<Option<PathBuf>> {
        let path = find(
            dir,
            &[
                &self.filename(number),
                &format!("{number}.txt"),
                &format!("{}{number}.txt", self.folders[0]),
            ],
        )?;
        if let Some(path) = &path
            && !at(path, fs::symlink_metadata(path))?.is_file()
        {
            return Err(format!("{} is not a regular file", path.display()));
        }
        Ok(path)
    }
}

pub fn discover() -> Option<PathBuf> {
    let mounts = fs::read_to_string("/proc/self/mountinfo").ok()?;
    mounts
        .lines()
        .filter_map(|line| line.split_ascii_whitespace().nth(4))
        .filter(|mount| {
            mount
                .rsplit('/')
                .next()
                .is_some_and(|name| name.eq_ignore_ascii_case("adv360"))
        })
        .map(|mount| PathBuf::from(mount.replace("\\040", " ").replace("\\134", "\\")))
        .find(|root| {
            directory(root, false).is_ok() && matches!(LAYOUT.locate(root, 1), Ok(Some(_)))
        })
}

fn data_dir() -> Result<PathBuf> {
    let absolute = |name| {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    absolute("XDG_DATA_HOME")
        .or_else(|| absolute("HOME").map(|home| home.join(".local/share")))
        .map(|base| base.join(env!("CARGO_PKG_NAME")))
        .ok_or_else(|| "Set XDG_DATA_HOME or HOME to an absolute path.".into())
}

pub fn local() -> Result<PathBuf> {
    let root = data_dir()?;
    initialize(&root)?;
    Ok(root)
}

fn initialize(root: &Path) -> Result<()> {
    directory(root, true)?;
    let layouts = LAYOUT.prepare(root)?;
    let lighting = LIGHTING.prepare(root)?;
    for n in 1..=9 {
        if LAYOUT.existing(&layouts, n)?.is_none() {
            write_new(
                &layouts.join(LAYOUT.filename(n)),
                "<base>\r\n<keypad>\r\n<function1>\r\n<function2>\r\n<function3>\r\n",
            )?;
        }
        if LIGHTING.existing(&lighting, n)?.is_none() {
            write_new(&lighting.join(LIGHTING.filename(n)), &default_lighting(n))?;
        }
    }
    Ok(())
}

fn default_lighting(number: u8) -> String {
    use std::fmt::Write;
    let color = [
        "[255][255][255]",
        "[000][255][255]",
        "[000][255][000]",
        "[255][000][000]",
        "[000][000][255]",
        "[255][255][000]",
        "[255][128][000]",
        "[000][255][128]",
        "[255][000][128]",
    ][usize::from(number - 1)];
    let mut text = format!("[IND1]>[caps][255][255][255]\r\n[IND2]>[prof]{color}\r\n");
    for n in [3, 6] {
        if n == 6 {
            text.push_str("[IND4]>[nmlk][255][255][255]\r\n[IND5]>[sclk][255][255][255]\r\n");
        }
        write!(
            text,
            "[IND{n}]>[layd][000][000][000]\r\n\
                      [IND{n}]>[layk][000][000][255]\r\n\
                      [IND{n}]>[lay1][255][255][255]\r\n\
                      [IND{n}]>[lay2][000][255][000]\r\n\
                      [IND{n}]>[lay3][255][000][000]\r\n"
        )
        .unwrap();
    }
    text
}

fn write_new(path: &Path, text: &str) -> Result<()> {
    let mut file = at(
        path,
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path),
    )?;
    let result = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all());
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    at(path, result)
}

pub fn export(folder: &Path, number: u8, profile: &Profile) -> Result<()> {
    check_number(number)?;
    directory(folder, false)?;
    let root = folder.join(format!("profile-{number}"));
    copy_files(
        &root,
        number,
        Some(&profile.layout),
        profile.lighting.as_deref(),
    )
}

fn copy_files(root: &Path, number: u8, layout: Option<&str>, lighting: Option<&str>) -> Result<()> {
    create_dir(root)?;
    for (part, text) in [(LAYOUT, layout), (LIGHTING, lighting)] {
        if let Some(text) = text {
            let dir = root.join(part.folders[0]);
            create_dir(&dir)?;
            write_new(&dir.join(part.filename(number)), text)?;
        }
    }
    Ok(())
}

impl Session {
    pub fn open(root: &Path, number: u8) -> Result<Self> {
        check_number(number)?;
        directory(root, false)?;
        let layout = LAYOUT
            .locate(root, number)?
            .ok_or_else(|| format!("No layout for profile {number} in {}", root.display()))?;
        let lighting = LIGHTING.locate(root, number)?;
        let saved = Profile {
            layout: at(&layout, fs::read_to_string(&layout))?,
            lighting: lighting
                .as_ref()
                .map(|p| at(p, fs::read_to_string(p)))
                .transpose()?,
        };
        Ok(Self {
            root: root.to_owned(),
            number,
            saved,
            layout,
            lighting,
        })
    }

    pub fn save(&mut self, profile: &Profile) -> Result<()> {
        if profile == &self.saved {
            return Ok(());
        }
        self.save_to(profile, &data_dir()?.join("backups"))
    }

    fn save_to(&mut self, profile: &Profile, backups: &Path) -> Result<()> {
        let layout = (profile.layout != self.saved.layout)
            .then(|| Pending::stage(&self.layout, &self.saved.layout, &profile.layout))
            .transpose()?;
        let lighting = match (&self.lighting, &self.saved.lighting, &profile.lighting) {
            (Some(path), Some(old), Some(new)) if old != new => {
                Some(Pending::stage(path, old, new)?)
            }
            (Some(_), Some(_), Some(_)) | (None, None, None) => None,
            _ => return Err("Saving cannot add or remove a lighting file.".into()),
        };

        directory(backups, true)?;
        let backup = backups.join(format!("profile-{}-{}", self.number, timestamp()));
        copy_files(
            &backup,
            self.number,
            layout.as_ref().map(|p| p.old),
            lighting.as_ref().map(|p| p.old),
        )?;

        let wrote_layout = layout.is_some();
        let wrote_lighting = lighting.is_some();
        install_pair(layout, lighting, &backup)?;
        if wrote_layout {
            self.saved.layout.clone_from(&profile.layout);
        }
        if wrote_lighting {
            self.saved.lighting.clone_from(&profile.lighting);
        }
        Ok(())
    }
}

fn install_pair(
    mut layout: Option<Pending<'_>>,
    mut lighting: Option<Pending<'_>>,
    backup: &Path,
) -> Result<()> {
    if let Some(change) = &mut layout {
        change.install()?;
    }
    if let Some(change) = &mut lighting
        && let Err(error) = change.install()
    {
        // A rename is atomic for one file, not the pair. Don't roll back over another editor.
        if let Some(first) = &layout
            && let Err(rollback) = first.undo()
        {
            return Err(format!(
                "{error}. Could not restore layout: {rollback}. Reload the profile. Backup: {}",
                backup.display()
            ));
        }
        return Err(error);
    }
    Ok(())
}

fn timestamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

struct Pending<'a> {
    target: &'a Path,
    temp: PathBuf,
    old: &'a str,
    new: &'a str,
}

impl<'a> Pending<'a> {
    fn stage(target: &'a Path, old: &'a str, new: &'a str) -> Result<Self> {
        Self::check(target, old)?;
        let temp = target.with_file_name(format!("adv-{}.tmp", timestamp()));
        write_new(&temp, new)?;
        Ok(Self {
            target,
            temp,
            old,
            new,
        })
    }

    fn check(target: &Path, old: &str) -> Result<()> {
        directory(target.parent().unwrap(), false)?;
        let meta = at(target, fs::symlink_metadata(target))?;
        if !meta.is_file() || at(target, fs::read(target))? != old.as_bytes() {
            return Err(format!(
                "{} changed on disk. Reload before saving.",
                target.display()
            ));
        }
        if meta.permissions().readonly() {
            return Err(format!("{} is read-only", target.display()));
        }
        Ok(())
    }

    fn install(&mut self) -> Result<()> {
        Self::check(self.target, self.old)?;
        at(self.target, fs::rename(&self.temp, self.target))?;
        self.temp.clear();
        Ok(())
    }

    fn undo(&self) -> Result<()> {
        Self::stage(self.target, self.new, self.old)?.install()
    }
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        if !self.temp.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.temp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Self {
            let dir =
                env::temp_dir().join(format!("keyglen-{}-{}", std::process::id(), timestamp()));
            create_dir(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn initializes_once_and_exports_without_overwriting() {
        let dir = Temp::new();
        let root = &dir.0;
        initialize(root).unwrap();
        let first = Session::open(root, 1).unwrap();
        let file = root.join("layouts/layout9.txt");
        fs::write(&file, "<base>\r\n[a]>[b]\r\n").unwrap();
        initialize(root).unwrap();
        let ninth = Session::open(root, 9).unwrap();
        assert_eq!(ninth.saved.layout, "<base>\r\n[a]>[b]\r\n");
        assert_ne!(first.saved.lighting, ninth.saved.lighting);
        export(root, 9, &ninth.saved).unwrap();
        assert!(export(root, 9, &first.saved).is_err());
        assert_eq!(
            Session::open(&root.join("profile-9"), 9).unwrap().saved,
            ninth.saved
        );
        assert!(export(root, 0, &first.saved).is_err());
        assert!(!root.join("profile-0").exists());
    }

    #[test]
    fn layout_only_save_preserves_original_name_and_exact_backup() {
        let dir = Temp::new();
        let root = &dir.0;
        let path = root.join("LaYouT/2.TXT");
        fs::create_dir(root.join("LaYouT")).unwrap();
        fs::write(&path, "<base>\r\n").unwrap();
        let mut session = Session::open(root, 2).unwrap();
        assert_eq!(session.saved.lighting, None);
        let backups = root.join("backups");
        let mut edit = Profile {
            layout: "<base>\r\n[a]>[b]\r\n".into(),
            lighting: Some(String::new()),
        };
        assert!(session.save_to(&edit, &backups).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "<base>\r\n");
        edit.lighting = None;
        session.save_to(&edit, &backups).unwrap();
        assert_eq!(session.saved, edit);
        assert_eq!(fs::read_to_string(&path).unwrap(), edit.layout);
        assert!(!root.join("lighting").exists());
        let backup = fs::read_dir(backups)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(
            Session::open(&backup, 2).unwrap().saved.layout,
            "<base>\r\n"
        );
    }

    #[test]
    fn concurrent_lighting_change_blocks_pair_and_cleans_staging() {
        let dir = Temp::new();
        let root = &dir.0;
        initialize(root).unwrap();
        let mut session = Session::open(root, 1).unwrap();
        let original = session.saved.clone();
        let edit = Profile {
            layout: "new".into(),
            lighting: Some("new".into()),
        };
        fs::write(root.join("lighting/led1.txt"), "external").unwrap();
        assert!(session.save_to(&edit, &root.join("backups")).is_err());
        assert_eq!(session.saved, original);
        let disk = Session::open(root, 1).unwrap().saved;
        assert_eq!(disk.layout, original.layout);
        assert_eq!(disk.lighting.as_deref(), Some("external"));
        assert_eq!(fs::read_dir(root.join("layouts")).unwrap().count(), 9);
    }

    #[test]
    fn lighting_save_leaves_layout_intact_even_after_backup_failure() {
        use std::os::unix::fs::MetadataExt;
        let dir = Temp::new();
        let root = &dir.0;
        let layout = root.join("LAYOUTS/Layout5.txt");
        let led = root.join("Lighting/LED5.TXT");
        fs::create_dir(root.join("LAYOUTS")).unwrap();
        fs::create_dir(root.join("Lighting")).unwrap();
        fs::write(&layout, "original").unwrap();
        fs::write(&led, "old").unwrap();
        let inode = layout.metadata().unwrap().ino();
        let mut session = Session::open(root, 5).unwrap();
        let mut edit = session.saved.clone();
        edit.lighting = Some("new".into());
        assert!(session.save_to(&edit, &layout).is_err());
        assert_eq!(fs::read_to_string(&led).unwrap(), "old");
        session.save_to(&edit, &root.join("backups")).unwrap();
        assert_eq!(fs::read_to_string(&led).unwrap(), "new");
        assert_eq!(layout.metadata().unwrap().ino(), inode);
        assert_eq!(session.saved, edit);
    }

    #[test]
    fn conflict_after_staging_restores_first_file_without_overwriting_second() {
        let dir = Temp::new();
        let layout = dir.0.join("layout1.txt");
        let led = dir.0.join("led1.txt");
        fs::write(&layout, "old layout").unwrap();
        fs::write(&led, "old lights").unwrap();
        let first = Pending::stage(&layout, "old layout", "new layout").unwrap();
        let second = Pending::stage(&led, "old lights", "new lights").unwrap();
        fs::write(&led, "external").unwrap();
        assert!(install_pair(Some(first), Some(second), &dir.0).is_err());
        assert_eq!(fs::read_to_string(layout).unwrap(), "old layout");
        assert_eq!(fs::read_to_string(led).unwrap(), "external");
    }

    #[test]
    fn refuses_linked_folders_and_substituted_files() {
        let dir = Temp::new();
        let root = &dir.0;
        initialize(root).unwrap();
        let mut session = Session::open(root, 3).unwrap();
        let target = root.join("layouts/layout3.txt");
        let other = root.join("layouts/layout4.txt");
        fs::remove_file(&target).unwrap();
        symlink(&other, &target).unwrap();
        let mut edit = session.saved.clone();
        edit.layout.clear();
        assert!(session.save_to(&edit, &root.join("backups")).is_err());
        assert_eq!(fs::read_to_string(&other).unwrap(), session.saved.layout);
        assert!(Session::open(root, 3).is_err());
        let linked = root.join("linked");
        fs::create_dir(&linked).unwrap();
        symlink(root.join("layouts"), linked.join("layouts")).unwrap();
        assert!(Session::open(&linked, 4).is_err());
    }
}
