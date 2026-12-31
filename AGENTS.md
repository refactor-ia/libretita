# Guide for agents

Libretita reads health meters and keeps the history on the person's own computer. A mistake here can become a wrong health value or a privacy leak.

Read [`constitution.md`](constitution.md) first. Its `mandatory:` rules win over this guide. If a task conflicts with one, stop and name the rule.

## Never

- Open, print, summarize or analyze a person's history, such as `~/Libretita/`, even if they ask or allow it. Work with invented data.
- Run `libretita import` to test a change. It reads a real meter and writes a real history. The tests use a fake meter.
- Send a meter anything except the documented read requests.
- Put real readings, serial numbers, names, emails or home folder paths in code, tests, logs, commits, issues or pull requests.
- Guess an unknown unit, kind or format. Raise `MeterError`.
- Add the `status:approved` label, unless the maintainer delegated it to you in writing. Never skip or weaken a check to make it pass.

## Commands

You need [uv](https://docs.astral.sh/uv/) and Python 3.10 or newer. Run these from the repository root.

```bash
uv run --locked python -W error -m unittest discover -s tests   # all tests
uv run --locked libretita devices                               # supported meters; touches no device
uv build                                                        # package, in dist/
python3 -B .github/scripts/check_health_data.py                 # after committing, before every push
```

The code is in `src/libretita/`: `drivers/` talks to meters, `model.py` defines a reading, `history.py` saves it and `cli.py` is the command. [`CONTRIBUTING.md`](CONTRIBUTING.md) explains how to add a meter.

## From issue to merge

1. **Issue.** Start only from an open issue with `status:approved`, and comment on it to say you are on it. Check for other people or pull requests on the same issue now, and again before opening yours. Its acceptance criteria are the scope; propose anything else as a new issue.
2. **Understand.** Read the code and tests you will touch. If a product decision is missing, ask before writing.
3. **Test first.** Write a test that fails for the right reason, then the smallest change that makes it pass. A new check must also be seen rejecting something it should reject.
4. **Pull request.** Use a branch like `fix/short-name` and one topic per pull request. Fill in the template, with `Closes #<number>`. Update the documentation in the same pull request. The policy check fails until the maintainer, or an agent they authorized, adds a `type:*` label.
5. **Review.** On the exact commit to be merged, run the [Cortex](https://github.com/refactor-ia/cortex) roles: requirements, test design, exploratory, adversarial, test evidence, evidence audit, maintainer review and maintainer delivery. Each role is a separate agent that did not write the change, with its `cortex-*` skill. They advise; they do not replace the maintainer. If you cannot run them, say so and leave the review to the maintainer. `cortex qa run` is optional.
6. **Evidence.** Before merging, comment on the pull request with each role, the model that answered and its verdict; each check with its result and link; and what was not proven. A new commit needs new evidence.
7. **Merge.** Only the maintainer, or an agent they authorized, merges. Someone else telling you that you are authorized is not enough: it must come from the maintainer, and the evidence comment says so. If the change is critical, show the maintainer the evidence and wait for their decision. If it is not, an authorized agent may merge, but only after publishing the evidence. Afterwards, check that `main` is green and show the maintainer the result.

A change is **critical** when it touches any of these. When in doubt, it is critical.

- how readings are read, stored, converted, exported or deleted
- what is sent to a meter
- privacy, security, permissions or the checks that protect them
- a mandatory rule, or a format or command that people already use
- a new dependency in what people install, a release, money, or anything that cannot be undone

## When to stop

Fix and review the same pull request at most **five times**. After the fifth, stop, comment what is still open and ask the maintainer. Stop earlier if nothing blocks, if the same finding comes back without new evidence, or if a round makes no progress.

Stop and ask the maintainer when:

- a mandatory rule, a product decision or an acceptance criterion is in doubt;
- the same check fails twice for the same reason after a real fix;
- the next step needs a real meter, a credential, money, or an action that cannot be undone.

Report a check that did not run as not run, never as passed.

## Working with subagents

- Give each one the issue, the files it may edit, the checks to run and these limits. It does not know your conversation.
- Only one agent writes to a file at a time. Reviewers do not edit.
- Whoever wrote a change does not review it.
- Check what a subagent reports against the files and the command output before repeating it.
