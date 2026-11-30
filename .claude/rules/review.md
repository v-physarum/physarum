# Rule review before a commit

Before offering or making a commit that changes Rust code, run the
`rule-reviewer` subagent on the changed files. Pass it the list of changed
file paths.

Fix every violation it reports, then run it again. Do not offer the commit
until it reports none. When offering the commit, state the reviewer's result:
the rule IDs it checked and any rule it could not check.

A change that touches no Rust code needs no review.
