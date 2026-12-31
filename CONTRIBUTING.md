# Adding a meter

You don't need to code to help: run `libretita doctor` with your meter connected and [open an issue](https://github.com/refactor-ia/libretita/issues/new/choose).

The [roadmap](ROADMAP.md) shows where the project is going.

If you work with an AI agent, point it to [`AGENTS.md`](AGENTS.md).

**Never publish real readings or serial numbers**, yours or anyone else's. Tests use made-up data.

## Writing a driver

A USB serial meter is one file in `src/libretita/drivers/`; it is picked up automatically. Use [`vivachek_ino.py`](src/libretita/drivers/vivachek_ino.py) as the example.

| Name | What it is |
|---|---|
| `ID`, `NAME` | Stable id stored in the history, and the name people see |
| `STATUS` | `"verified"` if checked against a real meter's screen, otherwise `"experimental"` |
| `KINDS` | What it measures: `glucose`, `ketone`, `blood_pressure`, `spo2`... |
| `USB_IDS` | Set of `(vendor, product)` |
| `BAUDRATE` | Serial speed |
| `HELP` | What to do when the meter doesn't answer |
| `read(port)` | Returns a list of [`Reading`](src/libretita/model.py), or raises `MeterError` |

Bluetooth and non-serial USB aren't supported yet. Open an issue first so we can design that together.

## Rules

- **Only read.** Never send a command that could erase or change the meter, and don't try random ones.
- **Don't guess.** On an unknown unit, type or checksum, raise `MeterError`. A wrong health value is worse than none.
- **Respect licenses.** Say where the protocol came from, and only copy code whose license allows it.
- Add a test with synthetic frames, and document the protocol in `docs/`.

```bash
uv run --locked python -W error -m unittest discover -s tests
uv build && uvx --from dist/*.whl libretita devices
```

GitHub runs the tests on Linux, Windows and an Intel Mac, and the package and [health data](docs/health-data.md) checks on Linux. A pull request that adds a dependency with a known vulnerability is rejected. The `result` check is green only when all of them passed.

If a macOS job is cancelled with "The job was not acquired by Runner", GitHub had no machine available and nothing was tested. A maintainer can re-run the failed jobs; do not treat it as passed. GitHub does not test Apple silicon for us, so say in your pull request if you tried it on one.

## Sending a change

1. Pick an unassigned issue with `status:approved`, or open one and wait for approval.
2. Comment with your plan.
3. Name your branch like `feat/short-name`, `fix/short-name` or `docs/short-name`.
4. Open a pull request that says `Closes #<number>`. A maintainer adds the `type:*` label; the policy check fails until then.

Please follow the [code of conduct](CODE_OF_CONDUCT.md) and report leaks or vulnerabilities [privately](SECURITY.md).
