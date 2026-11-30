# 6. Reports through local AI tools

- Status: Accepted
- Date: 2026-11-29
- Release: v0.0.16

## Context

`nalufx report` asks a language model to write the narrative about an
allocation. Until v0.0.15 that needed an API provider: an API key and a
model name. Most users already have Claude Code (`claude`), Codex
(`codex`) or Antigravity (`agy`) installed and signed in, so v0.0.16 can
run one of those tools as a subprocess, on the user's own subscription.

Running a signed-in tool raises three risks:

1. **Whose sign-in?** A tool acts as the one person signed in to it. A
   server answers many callers, so if it ran the tool, every caller
   would be using that person's account.
2. **What can the tool do?** These tools are agents. They can read
   files, run commands and keep sessions.
3. **What does it inherit?** A child process gets the parent's
   environment, and with it any API keys and other secrets set there.

The numbers are never at risk here. The model sees figures the engine
has already computed and writes words only (decision D8). Its reply
must match the report schema.

## Decision

AI tools are used by the CLI only, on the user's own machine. The HTTP
API always uses an API provider. Each run of a tool is confined by the
controls below, and each control has a test.

| Control | Where | Test |
| --- | --- | --- |
| The server refuses an AI tool as its provider, with the reason, when it reads its configuration | `nalufx-api/src/config.rs` (`llm`) | `config::tests::an_ai_tool_is_refused_as_the_servers_provider` |
| The provider registry the server uses refuses a tool's name | `nalufx-llms/src/registry.rs` (`from_env`) | `registry::tests::a_server_cannot_run_an_ai_tool` |
| Only the variables a tool needs to find its sign-in and reach the network are passed; everything else is cleared | `nalufx-llms/src/adapters/cli/mod.rs` (`PASSED_VARS`, `AiTool::own_vars`) | `tests/cli.rs::the_tool_sees_only_the_variables_it_needs` |
| Claude Code on Amazon Bedrock keeps its AWS sign-in only when `CLAUDE_CODE_USE_BEDROCK` is set, and only for `claude` | `adapters/cli/tool.rs` (`AiTool::cloud_vars`, `BEDROCK_VARS`) | `tests/cli.rs::claude_code_on_bedrock_keeps_its_aws_sign_in` |
| The tool runs in an empty scratch directory, removed afterwards | `adapters/cli/mod.rs` (`Scratch`) | `tests/cli.rs::the_tool_runs_in_an_empty_directory_of_its_own` |
| The tool's own tools are off where it has the switch, and no session is saved | `adapters/cli/tool.rs` (`invocation`) | `tool::tests::no_tool_gets_tools_or_keeps_a_session` |
| A time limit, after which the process is killed | `adapters/cli/mod.rs` (`DEFAULT_TIMEOUT`, `kill_on_drop`) | `tests/cli.rs::a_tool_past_its_time_limit_is_stopped` |
| A failure shows the tool's own words, trimmed to 600 characters | `adapters/cli/mod.rs` (`outcome`, `last_lines`) | `tests/cli.rs::a_failure_with_only_standard_error_says_what_it_wrote` |

The passed variables are the ones for programs and the home directory
(`PATH`, `HOME`, `XDG_*`, Windows profile paths), the desktop keyring
(`DBUS_SESSION_BUS_ADDRESS`), locale, proxies and certificate bundles.
Each tool also keeps its own settings variables: `CLAUDE_CONFIG_DIR`,
`CLAUDE_CODE_OAUTH_TOKEN` and `CLAUDE_CODE_USE_BEDROCK` for Claude Code, and `CODEX_HOME` for Codex.
`ANTHROPIC_API_KEY` and `OPENAI_API_KEY` are left out on purpose: a
tool that sees one may bill an API account instead of the subscription
the user chose.

## Consequences

- Claude Code set up for Amazon Bedrock (`CLAUDE_CODE_USE_BEDROCK`)
  keeps its AWS region, profile, credentials and Bedrock settings
  (`adapters::cli::BEDROCK_VARS`), because that is its sign-in. Those
  variables pass only for `claude` and only when the switch is set:
  otherwise AWS secrets stay behind like any other. Another cloud
  set-up, such as Google Vertex AI, still gets a sign-in error until
  its variables are added to `AiTool::cloud_vars`, with a test.
- Where a tool has no switch to turn off all of its own tools, the
  empty directory and the cleared environment are what confine it.
- A tool may still reach its own service over the network. That is how
  it writes the report, and it is the user's own account.
- The library's breaking changes for this feature (`agy` becomes
  `agy-api`, and `LlmError` gains `Tool`) are recorded under Breaking in
  the CHANGELOG for 0.0.16.
