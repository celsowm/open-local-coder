use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use git2::{BranchType, Repository, Signature, Status, StatusOptions};

#[derive(Debug, Clone, Default)]
pub struct GitPanelState {
    pub repo_found: bool,
    pub repo_root: Option<PathBuf>,
    pub branch_name: String,
    pub head_oid: String,
    pub clean: bool,
    pub staged: Vec<String>,
    pub unstaged: Vec<String>,
    pub untracked: Vec<String>,
    pub local_branches: Vec<String>,
    pub stashes: Vec<String>,
    pub conflicts: Vec<String>,
    pub notes: Vec<String>,
}

pub trait GitService {
    fn inspect(&self, root: &Path, focused_file: Option<&Path>) -> GitPanelState;
    fn stage_all(&self, root: &Path) -> Result<String, String>;
    fn unstage_all(&self, root: &Path) -> Result<String, String>;
    fn commit_all(&self, root: &Path, message: &str) -> Result<String, String>;
    fn checkout_branch(&self, root: &Path, branch_name: &str) -> Result<String, String>;
    fn create_and_checkout_branch(&self, root: &Path, branch_name: &str) -> Result<String, String>;
    fn stage_path(&self, root: &Path, path: &Path) -> Result<String, String>;
    fn unstage_path(&self, root: &Path, path: &Path) -> Result<String, String>;
    fn discard_path_changes(&self, root: &Path, path: &Path) -> Result<String, String>;
    fn stash_save(
        &self,
        root: &Path,
        message: &str,
        include_untracked: bool,
    ) -> Result<String, String>;
    fn stash_pop(&self, root: &Path, index: usize) -> Result<String, String>;
    fn stash_apply(&self, root: &Path, index: usize) -> Result<String, String>;
    fn stash_drop(&self, root: &Path, index: usize) -> Result<String, String>;
    fn cherry_pick(&self, root: &Path, commit: &str) -> Result<String, String>;
    fn merge_preview(
        &self,
        root: &Path,
        branch_name: &str,
        limit: usize,
    ) -> Result<Vec<String>, String>;
    fn rebase_preview(
        &self,
        root: &Path,
        onto_branch: &str,
        limit: usize,
    ) -> Result<Vec<String>, String>;
    fn file_history(&self, root: &Path, path: &Path, limit: usize) -> Vec<String>;
    fn blame_file(&self, root: &Path, path: &Path, max_lines: usize) -> Vec<String>;
}

pub struct RealGitService;

impl GitService for RealGitService {
    fn inspect(&self, root: &Path, focused_file: Option<&Path>) -> GitPanelState {
        inspect(root, focused_file)
    }
    fn stage_all(&self, root: &Path) -> Result<String, String> {
        stage_all(root)
    }
    fn unstage_all(&self, root: &Path) -> Result<String, String> {
        unstage_all(root)
    }
    fn commit_all(&self, root: &Path, message: &str) -> Result<String, String> {
        commit_all(root, message)
    }
    fn checkout_branch(&self, root: &Path, branch_name: &str) -> Result<String, String> {
        checkout_branch(root, branch_name)
    }
    fn create_and_checkout_branch(&self, root: &Path, branch_name: &str) -> Result<String, String> {
        create_and_checkout_branch(root, branch_name)
    }
    fn stage_path(&self, root: &Path, path: &Path) -> Result<String, String> {
        stage_path(root, path)
    }
    fn unstage_path(&self, root: &Path, path: &Path) -> Result<String, String> {
        unstage_path(root, path)
    }
    fn discard_path_changes(&self, root: &Path, path: &Path) -> Result<String, String> {
        discard_path_changes(root, path)
    }
    fn stash_save(
        &self,
        root: &Path,
        message: &str,
        include_untracked: bool,
    ) -> Result<String, String> {
        stash_save(root, message, include_untracked)
    }
    fn stash_pop(&self, root: &Path, index: usize) -> Result<String, String> {
        stash_pop(root, index)
    }
    fn stash_apply(&self, root: &Path, index: usize) -> Result<String, String> {
        stash_apply(root, index)
    }
    fn stash_drop(&self, root: &Path, index: usize) -> Result<String, String> {
        stash_drop(root, index)
    }
    fn cherry_pick(&self, root: &Path, commit: &str) -> Result<String, String> {
        cherry_pick(root, commit)
    }
    fn merge_preview(
        &self,
        root: &Path,
        branch_name: &str,
        limit: usize,
    ) -> Result<Vec<String>, String> {
        merge_preview(root, branch_name, limit)
    }
    fn rebase_preview(
        &self,
        root: &Path,
        onto_branch: &str,
        limit: usize,
    ) -> Result<Vec<String>, String> {
        rebase_preview(root, onto_branch, limit)
    }
    fn file_history(&self, root: &Path, path: &Path, limit: usize) -> Vec<String> {
        file_history(root, path, limit)
    }
    fn blame_file(&self, root: &Path, path: &Path, max_lines: usize) -> Vec<String> {
        blame_file(root, path, max_lines)
    }
}

pub fn inspect(root: &Path, _focused_file: Option<&Path>) -> GitPanelState {
    let mut repo = match Repository::discover(root) {
        Ok(repo) => repo,
        Err(error) => {
            return GitPanelState {
                repo_found: false,
                notes: vec![format!(
                    "No Git repository found from {}: {error}",
                    root.display()
                )],
                ..GitPanelState::default()
            }
        }
    };

    let repo_root = repo
        .workdir()
        .map(|path| path.to_path_buf())
        .or_else(|| repo.path().parent().map(|path| path.to_path_buf()));

    let branch_name = repo
        .head()
        .ok()
        .and_then(|head| head.shorthand().map(|name| name.to_string()))
        .unwrap_or_else(|| "DETACHED".to_string());

    let head_oid = repo
        .head()
        .ok()
        .and_then(|head| head.target())
        .map(short_oid)
        .unwrap_or_else(|| "(none)".to_string());

    let mut staged = Vec::new();
    let mut unstaged = Vec::new();
    let mut untracked = Vec::new();
    let mut notes = Vec::new();

    let mut status_options = StatusOptions::new();
    status_options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false)
        .renames_head_to_index(true)
        .renames_index_to_workdir(true);

    match repo.statuses(Some(&mut status_options)) {
        Ok(statuses) => {
            for entry in statuses.iter() {
                let status = entry.status();
                let path = entry.path().unwrap_or("?").to_string();

                if status.contains(Status::WT_NEW) {
                    untracked.push(path.clone());
                }

                if is_staged(status) {
                    staged.push(path.clone());
                }

                if is_unstaged(status) {
                    unstaged.push(path.clone());
                }
            }
        }
        Err(error) => notes.push(format!("Failed to read Git status: {error}")),
    }

    staged.sort();
    staged.dedup();
    unstaged.sort();
    unstaged.dedup();
    untracked.sort();
    untracked.dedup();

    let local_branches = list_local_branches_from_repo(&repo);
    let stashes = list_stashes_from_repo(&mut repo, 12);
    let conflicts = list_conflicts_from_repo(&repo, 24);

    let clean = staged.is_empty() && unstaged.is_empty() && untracked.is_empty();
    if clean {
        notes.push("Working tree is clean.".to_string());
    } else {
        notes.push(format!(
            "{} staged · {} unstaged · {} untracked",
            staged.len(),
            unstaged.len(),
            untracked.len()
        ));
    }

    GitPanelState {
        repo_found: true,
        repo_root,
        branch_name,
        head_oid,
        clean,
        staged,
        unstaged,
        untracked,
        local_branches,
        stashes,
        conflicts,
        notes,
    }
}

pub fn stash_save(root: &Path, message: &str, include_untracked: bool) -> Result<String, String> {
    let mut repo = Repository::discover(root).map_err(|e| format!("git discover failed: {e}"))?;
    let msg = if message.trim().is_empty() {
        "WIP (open-local-coder)".to_string()
    } else {
        message.trim().to_string()
    };

    let mut flags = git2::StashFlags::DEFAULT;
    if include_untracked {
        flags |= git2::StashFlags::INCLUDE_UNTRACKED;
    }

    let sig = repo
        .signature()
        .or_else(|_| Signature::now("open-local-coder", "open-local-coder@example.invalid"))
        .map_err(|e| format!("git signature failed: {e}"))?;

    repo.stash_save(&sig, &msg, Some(flags))
        .map_err(|e| format!("git stash save failed: {e}"))?;
    Ok(format!("Created stash: {msg}"))
}

pub fn stash_pop(root: &Path, index: usize) -> Result<String, String> {
    let mut repo = Repository::discover(root).map_err(|e| format!("git discover failed: {e}"))?;
    repo.stash_pop(index, None)
        .map_err(|e| format!("git stash pop failed: {e}"))?;
    Ok(format!("Popped stash@{{{index}}}."))
}

pub fn stash_apply(root: &Path, index: usize) -> Result<String, String> {
    let mut repo = Repository::discover(root).map_err(|e| format!("git discover failed: {e}"))?;
    repo.stash_apply(index, None)
        .map_err(|e| format!("git stash apply failed: {e}"))?;
    Ok(format!("Applied stash@{{{index}}}."))
}

pub fn stash_drop(root: &Path, index: usize) -> Result<String, String> {
    let mut repo = Repository::discover(root).map_err(|e| format!("git discover failed: {e}"))?;
    repo.stash_drop(index)
        .map_err(|e| format!("git stash drop failed: {e}"))?;
    Ok(format!("Dropped stash@{{{index}}}."))
}

pub fn cherry_pick(root: &Path, commit: &str) -> Result<String, String> {
    let commit = commit.trim();
    if commit.is_empty() {
        return Err("Type a commit hash first.".to_string());
    }

    let repo = Repository::discover(root).map_err(|e| format!("git discover failed: {e}"))?;
    let oid = git2::Oid::from_str(commit).map_err(|e| format!("invalid oid: {e}"))?;
    let commit = repo
        .find_commit(oid)
        .map_err(|e| format!("git commit lookup failed: {e}"))?;

    repo.cherrypick(&commit, None)
        .map_err(|e| format!("git cherry-pick failed: {e}"))?;

    Ok(format!(
        "Cherry-pick applied to index/workdir for {}. If there are conflicts, resolve and commit.",
        short_oid(commit.id())
    ))
}

pub fn conflict_preview(root: &Path, relative_path: &Path, max_lines: usize) -> Vec<String> {
    let repo = match Repository::discover(root) {
        Ok(r) => r,
        Err(e) => return vec![format!("No repo: {e}")],
    };
    let Some(workdir) = repo.workdir() else {
        return vec!["Bare repository: no workdir.".to_string()];
    };

    let abs = workdir.join(relative_path);
    let Ok(text) = fs::read_to_string(&abs) else {
        return vec![format!("Could not read {}", abs.display())];
    };

    let mut ours = Vec::new();
    let mut theirs = Vec::new();
    let mut base = Vec::new();
    let mut mode = 0; // 0=none,1=ours,2=base,3=theirs

    for line in text.lines() {
        if line.starts_with("<<<<<<<") {
            mode = 1;
            continue;
        }
        if line.starts_with("|||||||") {
            mode = 2;
            continue;
        }
        if line.starts_with("=======") {
            mode = 3;
            continue;
        }
        if line.starts_with(">>>>>>>") {
            mode = 0;
            continue;
        }

        match mode {
            1 => ours.push(line.to_string()),
            2 => base.push(line.to_string()),
            3 => theirs.push(line.to_string()),
            _ => {}
        }
    }

    let mut out = Vec::new();
    out.push(format!("Conflict viewer: {}", relative_path.display()));
    out.push("--- OURS ---".to_string());
    for l in ours.into_iter().take(max_lines) {
        out.push(l);
    }
    if !base.is_empty() {
        out.push("--- BASE ---".to_string());
        for l in base.into_iter().take(max_lines) {
            out.push(l);
        }
    }
    out.push("--- THEIRS ---".to_string());
    for l in theirs.into_iter().take(max_lines) {
        out.push(l);
    }
    out
}

pub fn stage_all(root: &Path) -> Result<String, String> {
    let repo =
        Repository::discover(root).map_err(|error| format!("git discover failed: {error}"))?;
    let mut index = repo
        .index()
        .map_err(|error| format!("git index open failed: {error}"))?;

    let mut status_options = StatusOptions::new();
    status_options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);

    let statuses = repo
        .statuses(Some(&mut status_options))
        .map_err(|error| format!("git status read failed: {error}"))?;

    for entry in statuses.iter() {
        let Some(path) = entry.path() else { continue };
        let relative = Path::new(path);
        let status = entry.status();

        if status.contains(Status::WT_DELETED) || status.contains(Status::INDEX_DELETED) {
            let _ = index.remove_path(relative);
        } else {
            let _ = index.add_path(relative);
        }
    }

    index
        .write()
        .map_err(|error| format!("git index write failed: {error}"))?;
    Ok("Staged all detected changes.".to_string())
}

pub fn unstage_all(root: &Path) -> Result<String, String> {
    let repo =
        Repository::discover(root).map_err(|error| format!("git discover failed: {error}"))?;
    let mut index = repo
        .index()
        .map_err(|error| format!("git index open failed: {error}"))?;

    match repo.head() {
        Ok(head) => {
            if let Some(oid) = head.target() {
                let commit = repo
                    .find_commit(oid)
                    .map_err(|error| format!("git head commit read failed: {error}"))?;
                let tree = commit
                    .tree()
                    .map_err(|error| format!("git head tree read failed: {error}"))?;
                index
                    .read_tree(&tree)
                    .map_err(|error| format!("git index reset failed: {error}"))?;
            } else {
                index
                    .clear()
                    .map_err(|error| format!("git index clear failed: {error}"))?;
            }
        }
        Err(_) => {
            index
                .clear()
                .map_err(|error| format!("git index clear failed: {error}"))?;
        }
    }

    index
        .write()
        .map_err(|error| format!("git index write failed: {error}"))?;
    Ok("Reset the staging area to HEAD.".to_string())
}

pub fn commit_all(root: &Path, message: &str) -> Result<String, String> {
    let message = message.trim();
    if message.is_empty() {
        return Err("Type a commit message first.".to_string());
    }

    let repo =
        Repository::discover(root).map_err(|error| format!("git discover failed: {error}"))?;
    let mut index = repo
        .index()
        .map_err(|error| format!("git index open failed: {error}"))?;

    let mut status_options = StatusOptions::new();
    status_options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);

    let statuses = repo
        .statuses(Some(&mut status_options))
        .map_err(|error| format!("git status read failed: {error}"))?;

    for entry in statuses.iter() {
        let Some(path) = entry.path() else { continue };
        let relative = Path::new(path);
        let status = entry.status();

        if status.contains(Status::WT_DELETED) || status.contains(Status::INDEX_DELETED) {
            let _ = index.remove_path(relative);
        } else {
            let _ = index.add_path(relative);
        }
    }

    index
        .write()
        .map_err(|error| format!("git index write failed: {error}"))?;
    let tree_id = index
        .write_tree()
        .map_err(|error| format!("git write tree failed: {error}"))?;
    let tree = repo
        .find_tree(tree_id)
        .map_err(|error| format!("git tree lookup failed: {error}"))?;

    let signature = repo
        .signature()
        .or_else(|_| Signature::now("open-local-coder", "open-local-coder@example.local"))
        .map_err(|error| format!("git signature failed: {error}"))?;

    let head_commit = repo
        .head()
        .ok()
        .and_then(|head| head.target())
        .and_then(|oid| repo.find_commit(oid).ok());

    let commit_id = match head_commit.as_ref() {
        Some(parent) => repo
            .commit(
                Some("HEAD"),
                &signature,
                &signature,
                message,
                &tree,
                &[parent],
            )
            .map_err(|error| format!("git commit failed: {error}"))?,
        None => repo
            .commit(Some("HEAD"), &signature, &signature, message, &tree, &[])
            .map_err(|error| format!("git first commit failed: {error}"))?,
    };

    Ok(format!("Created commit {}", short_oid(commit_id)))
}

pub fn checkout_branch(root: &Path, branch_name: &str) -> Result<String, String> {
    let branch_name = branch_name.trim();
    if branch_name.is_empty() {
        return Err("Type a branch name first.".to_string());
    }

    let repo =
        Repository::discover(root).map_err(|error| format!("git discover failed: {error}"))?;
    let reference_name = format!("refs/heads/{branch_name}");
    let (object, reference) = repo
        .revparse_ext(&reference_name)
        .or_else(|_| repo.revparse_ext(branch_name))
        .map_err(|error| format!("git could not resolve branch '{branch_name}': {error}"))?;

    repo.checkout_tree(&object, None)
        .map_err(|error| format!("git checkout failed: {error}"))?;

    if let Some(reference) = reference {
        let name = reference
            .name()
            .ok_or_else(|| "git reference name was not valid UTF-8".to_string())?;
        repo.set_head(name)
            .map_err(|error| format!("git set HEAD failed: {error}"))?;
    } else {
        repo.set_head_detached(object.id())
            .map_err(|error| format!("git detached HEAD failed: {error}"))?;
    }

    Ok(format!("Checked out {branch_name}"))
}

pub fn create_and_checkout_branch(root: &Path, branch_name: &str) -> Result<String, String> {
    let branch_name = branch_name.trim();
    if branch_name.is_empty() {
        return Err("Type a branch name first.".to_string());
    }

    let repo =
        Repository::discover(root).map_err(|error| format!("git discover failed: {error}"))?;

    if repo.find_branch(branch_name, BranchType::Local).is_err() {
        let head_commit = repo
            .head()
            .and_then(|head| head.peel_to_commit())
            .map_err(|error| format!("git could not read HEAD commit: {error}"))?;

        repo.branch(branch_name, &head_commit, false)
            .map_err(|error| format!("git branch creation failed: {error}"))?;
    }

    checkout_branch(root, branch_name)?;
    Ok(format!("Created/switched to {branch_name}"))
}

pub fn stage_path(root: &Path, path: &Path) -> Result<String, String> {
    let (repo_root, relative) = repo_root_and_relative(root, path)?;
    run_git(repo_root.as_path(), &["add", "--", &relative])?;
    Ok(format!("Staged {relative}"))
}

pub fn unstage_path(root: &Path, path: &Path) -> Result<String, String> {
    let (repo_root, relative) = repo_root_and_relative(root, path)?;
    if run_git(
        repo_root.as_path(),
        &["restore", "--staged", "--", &relative],
    )
    .is_err()
    {
        run_git(repo_root.as_path(), &["reset", "HEAD", "--", &relative])?;
    }
    Ok(format!("Unstaged {relative}"))
}

pub fn discard_path_changes(root: &Path, path: &Path) -> Result<String, String> {
    let repo =
        Repository::discover(root).map_err(|error| format!("git discover failed: {error}"))?;
    let workdir = repo
        .workdir()
        .ok_or_else(|| "Bare repositories are not supported here.".to_string())?
        .to_path_buf();

    let relative = path
        .strip_prefix(&workdir)
        .map_err(|_| format!("{} is outside the repo workdir.", path.display()))?
        .to_string_lossy()
        .replace('\\', "/");

    let status = repo
        .status_file(Path::new(&relative))
        .unwrap_or(Status::empty());

    if status.contains(Status::WT_NEW) {
        let _ = fs::remove_file(path);
        let _ = fs::remove_dir_all(path);
        return Ok(format!("Removed untracked {relative}"));
    }

    if run_git(
        workdir.as_path(),
        &["restore", "--worktree", "--source=HEAD", "--", &relative],
    )
    .is_err()
    {
        run_git(workdir.as_path(), &["checkout", "--", &relative])?;
    }

    Ok(format!("Discarded worktree changes for {relative}"))
}

pub fn blame_file(root: &Path, path: &Path, max_lines: usize) -> Vec<String> {
    let Ok((repo_root, relative)) = repo_root_and_relative(root, path) else {
        return vec!["Open a tracked file inside the repo to preview blame.".to_string()];
    };

    git_lines(
        repo_root.as_path(),
        &[
            "blame",
            "--date",
            "short",
            "-L",
            &format!("1,{max_lines}"),
            "--",
            &relative,
        ],
        max_lines + 2,
    )
}

pub fn file_history(root: &Path, path: &Path, limit: usize) -> Vec<String> {
    let Ok((repo_root, relative)) = repo_root_and_relative(root, path) else {
        return vec!["Open a tracked file inside the repo to preview file history.".to_string()];
    };

    git_lines(
        repo_root.as_path(),
        &[
            "log",
            "--oneline",
            "-n",
            &limit.to_string(),
            "--",
            &relative,
        ],
        limit + 2,
    )
}

pub fn merge_preview(root: &Path, branch_name: &str, limit: usize) -> Result<Vec<String>, String> {
    let branch_name = branch_name.trim();
    if branch_name.is_empty() {
        return Err("Type a branch name to preview a merge.".to_string());
    }

    let repo_root = repo_root(root)?;
    let mut lines = Vec::new();

    let summary = git_lines(
        repo_root.as_path(),
        &[
            "log",
            "--oneline",
            "--left-right",
            "--decorate",
            &format!("HEAD...{branch_name}"),
        ],
        limit,
    );
    lines.extend(summary);

    let stat = git_lines(
        repo_root.as_path(),
        &["diff", "--stat", &format!("HEAD...{branch_name}")],
        limit,
    );

    if !stat.is_empty() {
        lines.push("—".to_string());
        lines.extend(stat);
    }

    if lines.is_empty() {
        lines.push(format!("No merge preview data for {branch_name}."));
    }

    Ok(lines.into_iter().take(limit + 3).collect())
}

pub fn rebase_preview(root: &Path, onto_branch: &str, limit: usize) -> Result<Vec<String>, String> {
    let onto_branch = onto_branch.trim();
    if onto_branch.is_empty() {
        return Err("Type a branch name to preview a rebase.".to_string());
    }

    let repo_root = repo_root(root)?;
    let mut lines = git_lines(
        repo_root.as_path(),
        &[
            "log",
            "--oneline",
            "--decorate",
            &format!("{onto_branch}..HEAD"),
        ],
        limit,
    );

    if lines.is_empty() {
        lines.push(format!(
            "No local commits would be replayed when rebasing onto {onto_branch}."
        ));
    } else {
        lines.insert(
            0,
            format!("Commits that would replay when rebasing onto {onto_branch}:"),
        );
    }

    Ok(lines)
}

fn repo_root(root: &Path) -> Result<PathBuf, String> {
    let repo =
        Repository::discover(root).map_err(|error| format!("git discover failed: {error}"))?;
    repo.workdir()
        .map(|path| path.to_path_buf())
        .or_else(|| repo.path().parent().map(|path| path.to_path_buf()))
        .ok_or_else(|| "Repository root was not available.".to_string())
}

fn repo_root_and_relative(root: &Path, path: &Path) -> Result<(PathBuf, String), String> {
    let repo_root = repo_root(root)?;
    let relative = path
        .strip_prefix(&repo_root)
        .map_err(|_| format!("{} is outside the repo workdir.", path.display()))?
        .to_string_lossy()
        .replace('\\', "/");
    Ok((repo_root, relative))
}

fn run_git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|error| format!("failed to launch git: {error}"))?;

    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

        if !stdout.is_empty() {
            Ok(stdout)
        } else if !stderr.is_empty() {
            Ok(stderr)
        } else {
            Ok("git command completed.".to_string())
        }
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();

        if !stderr.is_empty() {
            Err(stderr)
        } else if !stdout.is_empty() {
            Err(stdout)
        } else {
            Err("git command failed.".to_string())
        }
    }
}

fn git_lines(root: &Path, args: &[&str], max_lines: usize) -> Vec<String> {
    match run_git(root, args) {
        Ok(text) => {
            let mut lines: Vec<String> = text
                .lines()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty())
                .take(max_lines)
                .map(|line| line.to_string())
                .collect();

            if lines.is_empty() {
                lines.push("No lines returned.".to_string());
            }

            lines
        }
        Err(error) => vec![error],
    }
}

fn list_local_branches_from_repo(repo: &Repository) -> Vec<String> {
    let mut branches = Vec::new();

    if let Ok(iter) = repo.branches(Some(BranchType::Local)) {
        for item in iter.flatten() {
            let (branch, _) = item;
            if let Ok(Some(name)) = branch.name() {
                branches.push(name.to_string());
            }
        }
    }

    branches.sort();
    branches
}

fn is_staged(status: Status) -> bool {
    status.contains(Status::INDEX_NEW)
        || status.contains(Status::INDEX_MODIFIED)
        || status.contains(Status::INDEX_DELETED)
        || status.contains(Status::INDEX_RENAMED)
        || status.contains(Status::INDEX_TYPECHANGE)
}

fn is_unstaged(status: Status) -> bool {
    status.contains(Status::WT_MODIFIED)
        || status.contains(Status::WT_DELETED)
        || status.contains(Status::WT_RENAMED)
        || status.contains(Status::WT_TYPECHANGE)
}

fn short_oid(oid: git2::Oid) -> String {
    oid.to_string().chars().take(8).collect()
}

fn list_stashes_from_repo(repo: &mut Repository, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let _ = repo.stash_foreach(|index, name, oid| {
        if out.len() >= max {
            return false;
        }
        out.push(format!("stash@{{{index}}} {} {}", short_oid(*oid), name));
        true
    });
    out
}

fn list_conflicts_from_repo(repo: &Repository, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(index) = repo.index() else { return out };
    if !index.has_conflicts() {
        return out;
    }

    let Ok(mut conflicts) = index.conflicts() else {
        return out;
    };
    while let Some(Ok(conflict)) = conflicts.next() {
        if out.len() >= max {
            break;
        }
        let path = conflict
            .our
            .as_ref()
            .or(conflict.their.as_ref())
            .or(conflict.ancestor.as_ref())
            .and_then(|e| std::str::from_utf8(&e.path).ok())
            .unwrap_or("(unknown)");
        out.push(path.to_string());
    }
    out.sort();
    out.dedup();
    out
}
