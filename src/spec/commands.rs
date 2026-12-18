// @arch module core: Slash commands of the Agent input in the spec editor
//! Each one is either a key the editor already has, or a question the agent can answer with the
//! tools it already has, so a command never does something that the keys and the chat cannot.
// @arch node: The commands, in the order of the menu
pub(super) const COMMANDS: &[(&str, &str)] = &[
    ("/fix", "Ask the agent to repair the Lean failures"),
    ("/suggest", "Ask the agent for changes to the intent"),
    (
        "/reword",
        "Ask the agent for wordings that unblock a phrase",
    ),
    ("/explain", "Ask the agent what is proved, open and assumed"),
    ("/agents", "Switch between endo, claude, codex and your own"),
    ("/refine", "Work on the next property · Ctrl+R"),
    ("/check", "Check the Lean file · Ctrl+D"),
    ("/undo", "Go back one revision · Ctrl+Z"),
    ("/redo", "Go forward one revision · Ctrl+Y"),
    ("/history", "Browse revisions and branches · Ctrl+H"),
    ("/chats", "Browse questions on every branch · F10"),
    ("/workflow", "Show the verification workflow · Ctrl+V"),
    ("/dismiss", "Drop the wordings the agent offered"),
    ("/clear", "Start a new conversation on this revision"),
    ("/open", "Open or start a project · Ctrl+O"),
    ("/save", "Write the spec file · Ctrl+S"),
    ("/update", "Install the latest release of Endo"),
    ("/changelog", "Show what the recent releases changed"),
    ("/quit", "Leave the editor · Ctrl+Q"),
    ("/help", "Show commands and keys"),
];

pub(super) const KEYS: &str = "Keys in this input
Enter sends · Shift/Alt+Enter adds a line · ! runs a shell command
Ctrl+A/E line start/end · Alt+B/F by word · ↑ ↓ lines, then earlier prompts
Alt+Backspace cuts a word · Alt+D the next one · Ctrl+W to a space
Ctrl+U/K cut to the start or end of the line · Ctrl+Y puts a cut back
With an empty input, Ctrl+U/K/W are the editor's own shortcuts
Click a suggestion to use it · Ctrl+U walks them, then Tab accepts";

// @arch node: The question an agent command stands for. Words after the command narrow it
pub(super) fn expand(line: &str) -> String {
    let (command, rest) = line
        .split_once(char::is_whitespace)
        .map_or((line, ""), |(c, r)| (c, r.trim()));
    let task = match command {
        "/fix" => {
            "Repair the Lean file. Work from failures, first one first, and check after each edit. \
             If there are none, run lean_check. If the file passes, work on the blocker in goals \
             instead. Keep every statement and the meaning of every linked phrase. If a statement \
             is false, do not weaken it silently: give the counterexample and offer the intent \
             wording that would be true with intent_propose. Keep the links current."
        }
        "/suggest" => {
            "Review the intent against the Lean, the goals, the links and the last check. Offer up \
             to three changes to the intent with intent_propose: an ambiguity that changes what \
             must be proved, a missing edge case or limit, or a claim the Lean contradicts. Edit \
             nothing. Then say in one sentence each why they matter."
        }
        "/reword" => {
            "For each blocked goal, and each question in goals, offer the author two or three \
             wordings with intent_propose. Use the goal's exact phrase as old each time, so that \
             the wordings appear as alternatives. Each must fit the sentence, be true of the \
             current Lean, be provable as a theorem about it, and differ from the others in what \
             it promises. Edit nothing. Then say in one sentence what the choice depends on."
        }
        "/explain" => {
            "Explain in plain English what Lean has established about the intent, what is still \
             open, and every assumption or limit in the statements that the intent does not \
             mention. Edit nothing."
        }
        _ => return line.to_owned(),
    };
    if rest.is_empty() {
        task.into()
    } else {
        format!("{task}\n\nThe user adds: {rest}")
    }
}

// @arch node: Rows of the completion menu for what is typed
pub(super) fn menu(line: &str) -> Vec<(String, String)> {
    if let Some(typed) = line.strip_prefix("/agents ") {
        return crate::tui::input::agent_rows(typed);
    }
    COMMANDS
        .iter()
        .filter(|(name, _)| line.starts_with('/') && name.starts_with(line))
        .map(|(name, about)| (name.to_string(), about.to_string()))
        .collect()
}

#[cfg(test)]
#[test]
fn agent_commands_expand_and_everything_else_is_left_alone() {
    assert!(expand("/fix").contains("intent_propose"));
    assert!(expand("/fix only L3").ends_with("The user adds: only L3"));
    for line in ["/fixed", "why does /fix fail?", "/usr/bin is a path"] {
        assert_eq!(expand(line), line);
    }
    assert_eq!(menu("/re").len(), 3);
    assert_eq!(menu("/agents cl")[0].0, "claude");
    assert!(menu("fix").is_empty() && menu("/fix it").is_empty());
}
