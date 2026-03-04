use crate::app::Message;
use crate::git_panel::GitPanelState;
use crate::theme;
use iced::widget::{button, container, row, text, text_input, Column};
use iced::{Element, Length};
use std::path::PathBuf;

pub struct GitUI {
    pub commit_message: String,
    pub branch_input: String,
    pub selected_path: Option<PathBuf>,
    pub selected_stash: Option<usize>,
    pub stash_message: String,
    pub cherry_pick: String,
    pub conflict_preview: Vec<String>,
    pub file_log: Vec<String>,
    pub blame_preview: Vec<String>,
    pub merge_preview: Vec<String>,
    pub rebase_preview: Vec<String>,
}

impl GitUI {
    pub fn new() -> Self {
        Self {
            commit_message: String::new(),
            branch_input: String::new(),
            selected_path: None,
            selected_stash: None,
            stash_message: String::new(),
            cherry_pick: String::new(),
            conflict_preview: vec!["No conflicts selected.".to_string()],
            file_log: vec!["Open a tracked file to preview Git history.".to_string()],
            blame_preview: vec!["Open a tracked file to preview git blame.".to_string()],
            merge_preview: vec!["Type a branch name, then click Merge preview.".to_string()],
            rebase_preview: vec!["Type a branch name, then click Rebase preview.".to_string()],
        }
    }

    fn sec(label: &str) -> iced::widget::Container<'static, Message> {
        container(text(label.to_string()).size(10))
            .padding([3, 8])
            .style(theme::panel_header_style)
            .width(Length::Fill)
    }

    pub fn view_sidebar_section(
        &self,
        git_panel: &GitPanelState,
        primary_root_name: Option<&str>,
        multi_root: bool,
    ) -> Element<'_, Message> {
        let mut panel = Column::new().spacing(6);

        // ── Git ──────────────────────────────────────────────────────────────
        panel = panel.push(Self::sec("GIT"));
        if multi_root {
            if let Some(name) = primary_root_name {
                panel = panel.push(
                    text(format!("Source Control is using the primary root: {name}")).size(12),
                );
            }
        }
        if git_panel.repo_found {
            if let Some(root) = &git_panel.repo_root {
                panel = panel.push(text(format!("Repo: {}", root.display())).size(12));
            }
            panel = panel.push(
                text(format!(
                    "⎇ {} @ {}{}",
                    git_panel.branch_name,
                    git_panel.head_oid,
                    if git_panel.clean {
                        " · clean"
                    } else {
                        " · dirty"
                    }
                ))
                .size(13),
            );
        } else {
            panel = panel.push(text("No repository discovered.").size(13));
        }

        for note in &git_panel.notes {
            panel = panel.push(text(format!("• {note}")).size(13));
        }

        panel = panel.push(
            text_input("Commit message…", &self.commit_message)
                .on_input(Message::GitCommitMessageChanged)
                .padding(8)
                .style(theme::text_input_style),
        );
        panel = panel.push(
            row![
                button("↺")
                    .on_press(Message::RefreshGit)
                    .style(theme::toolbar_button_style),
                button("+ Stage")
                    .on_press(Message::StageAllGit)
                    .style(theme::toolbar_button_style),
                button("− Unstage")
                    .on_press(Message::UnstageAllGit)
                    .style(theme::toolbar_button_style),
                button("✓ Commit")
                    .on_press(Message::CommitGit)
                    .style(theme::accent_button_style),
            ]
            .spacing(4),
        );
        panel = panel.push(
            row![
                button("Stage file")
                    .on_press(Message::StageFocusedGit)
                    .style(theme::toolbar_button_style),
                button("Unstage")
                    .on_press(Message::UnstageFocusedGit)
                    .style(theme::toolbar_button_style),
                button("Discard")
                    .on_press(Message::DiscardFocusedGit)
                    .style(theme::danger_button_style),
            ]
            .spacing(4),
        );

        // Stash
        panel = panel.push(Self::sec("STASH"));
        panel = panel.push(
            text_input("stash message", &self.stash_message)
                .on_input(Message::GitStashMessageChanged)
                .padding(8)
                .style(theme::text_input_style),
        );
        panel = panel.push(
            row![
                button("Save")
                    .on_press(Message::StashSave)
                    .style(theme::toolbar_button_style),
                button("Apply")
                    .on_press(Message::StashApply)
                    .style(theme::toolbar_button_style),
                button("Pop")
                    .on_press(Message::StashPop)
                    .style(theme::toolbar_button_style),
                button("Drop")
                    .on_press(Message::StashDrop)
                    .style(theme::danger_button_style),
            ]
            .spacing(4),
        );

        if git_panel.stashes.is_empty() {
            panel = panel.push(text("No stashes.").size(13));
        } else {
            for line in &git_panel.stashes {
                let index = line
                    .split('{')
                    .nth(1)
                    .and_then(|s| s.split('}').next())
                    .and_then(|s| s.parse::<usize>().ok());

                if let Some(i) = index {
                    let prefix = if self.selected_stash == Some(i) {
                        "●"
                    } else {
                        "○"
                    };
                    panel = panel.push(
                        button(text(format!("{prefix} {line}")).size(13))
                            .on_press(Message::SelectStash(i))
                            .style(theme::explorer_button_style)
                            .width(Length::Fill),
                    );
                } else {
                    panel = panel.push(text(line.clone()).size(13));
                }
            }
        }

        // Cherry-pick
        panel = panel.push(Self::sec("CHERRY-PICK"));
        panel = panel.push(
            row![
                text_input("commit oid", &self.cherry_pick)
                    .on_input(Message::GitCherryPickChanged)
                    .padding(8)
                    .style(theme::text_input_style)
                    .width(Length::Fill),
                button("Pick")
                    .on_press(Message::CherryPick)
                    .style(theme::accent_button_style),
            ]
            .spacing(4),
        );

        // Branches
        panel = panel.push(Self::sec("BRANCHES"));
        panel = panel.push(
            text_input("Branch name", &self.branch_input)
                .on_input(Message::GitBranchInputChanged)
                .padding(8)
                .style(theme::text_input_style),
        );
        panel = panel.push(
            row![
                button("Checkout")
                    .on_press(Message::CheckoutGitBranch)
                    .style(theme::toolbar_button_style),
                button("Create")
                    .on_press(Message::CreateGitBranch)
                    .style(theme::accent_button_style),
                button("Merge prev")
                    .on_press(Message::PreviewMergeGit)
                    .style(theme::toolbar_button_style),
                button("Rebase prev")
                    .on_press(Message::PreviewRebaseGit)
                    .style(theme::toolbar_button_style),
            ]
            .spacing(4),
        );

        if git_panel.local_branches.is_empty() {
            panel = panel.push(text("No local branches found.").size(13));
        } else {
            for branch in &git_panel.local_branches {
                panel = panel.push(text(format!("• {branch}")).size(13));
            }
        }

        // File lists
        panel = panel.push(Self::sec("STAGED"));
        if git_panel.staged.is_empty() {
            panel = panel.push(text("Nothing staged.").size(13));
        } else {
            for item in &git_panel.staged {
                if let Some(root) = &git_panel.repo_root {
                    panel = panel.push(
                        button(text(format!("+ {item}")).size(13))
                            .on_press(Message::OpenGitItem(root.join(item)))
                            .style(theme::explorer_button_style)
                            .width(Length::Fill),
                    );
                } else {
                    panel = panel.push(text(format!("• {item}")).size(13));
                }
            }
        }

        panel = panel.push(Self::sec("UNSTAGED"));
        if git_panel.unstaged.is_empty() {
            panel = panel.push(text("No unstaged tracked changes.").size(13));
        } else {
            for item in &git_panel.unstaged {
                if let Some(root) = &git_panel.repo_root {
                    panel = panel.push(
                        button(text(format!("~ {item}")).size(13))
                            .on_press(Message::OpenGitItem(root.join(item)))
                            .style(theme::explorer_button_style)
                            .width(Length::Fill),
                    );
                } else {
                    panel = panel.push(text(format!("• {item}")).size(13));
                }
            }
        }

        panel = panel.push(Self::sec("UNTRACKED"));
        if git_panel.untracked.is_empty() {
            panel = panel.push(text("No untracked files.").size(13));
        } else {
            for item in &git_panel.untracked {
                if let Some(root) = &git_panel.repo_root {
                    panel = panel.push(
                        button(text(format!("? {item}")).size(13))
                            .on_press(Message::OpenGitItem(root.join(item)))
                            .style(theme::explorer_button_style)
                            .width(Length::Fill),
                    );
                } else {
                    panel = panel.push(text(format!("• {item}")).size(13));
                }
            }
        }

        panel = panel.push(Self::sec("CONFLICTS"));
        if git_panel.conflicts.is_empty() {
            panel = panel.push(text("No index conflicts detected.").size(13));
        } else {
            for item in &git_panel.conflicts {
                if let Some(root) = &git_panel.repo_root {
                    panel = panel.push(
                        button(text(format!("⚠ {item}")).size(13))
                            .on_press(Message::OpenGitConflict(root.join(item)))
                            .style(theme::danger_button_style)
                            .width(Length::Fill),
                    );
                } else {
                    panel = panel.push(text(format!("• {item}")).size(13));
                }
            }
        }

        panel.into()
    }
}
