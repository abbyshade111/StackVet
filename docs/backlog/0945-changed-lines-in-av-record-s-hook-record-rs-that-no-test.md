# Changed lines in av-record's hook_record.rs that no test noticed, from the first weekly run

**Status:** claimed by cloud session funny-thompson, 2026-12-27

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/hook_record.rs` and ran
`av-record`'s tests after each. 51 changes survived: every test still passed. Each line below is the line and column,
the change made there, and the function it is in.

```
107:29: replace * with +
107:29: replace * with /
108:31: replace * with +
125:5: replace record_of -> Option<PathBuf> with None
125:5: replace record_of -> Option<PathBuf> with Some(Default::default())
206:34: replace match guard matches!(tool, "Bash" | "PowerShell") with true in line_of
213:22: replace match guard input["tool_input"].is_null() with false in line_of
608:5: replace command -> Result<()> with Ok(())
648:22: replace == with != in command
653:70: replace + with * in command
653:70: replace + with - in command
655:13: replace && with || in command
660:12: delete ! in command
669:5: replace now -> String with "xyzzy".into()
669:5: replace now -> String with String::new()
883:24: replace match guard !fenced with true in sentences
886:31: replace match guard !fenced && !in_code with true in sentences
886:39: replace && with || in sentences
887:31: replace match guard !fenced && !in_code with true in sentences
887:39: replace && with || in sentences
936:46: replace && with || in only_some
937:39: replace && with || in only_some
938:28: replace + with * in only_some
940:66: replace + with * in only_some
944:27: replace + with * in only_some
948:27: replace + with * in only_some
1024:17: replace && with || in taken_back
1024:26: replace + with * in taken_back
1026:25: replace && with || in taken_back
1031:17: replace && with || in taken_back
1412:42: replace && with || in hides_result_of
1416:49: replace && with || in hides_result_of
1416:73: replace && with || in hides_result_of
1564:40: replace && with || in runner_is_the_command
1568:14: replace match guard p == "py" || p.starts_with("python") with true in runner_is_the_command
1579:29: replace && with || in runner_is_the_command
1603:65: replace + with * in read
1603:65: replace + with - in read
1970:5: replace read_for -> sv_report::hook::HookSeen with Default::default()
1973:13: delete field not_read from struct sv_report::hook::HookSeen expression in read_for
1994:5: replace bytes_for -> Option<Vec<u8>> with None
1994:5: replace bytes_for -> Option<Vec<u8>> with Some(vec![0])
1994:5: replace bytes_for -> Option<Vec<u8>> with Some(vec![1])
1994:5: replace bytes_for -> Option<Vec<u8>> with Some(vec![])
1995:8: delete ! in bytes_for
2000:40: replace + with * in bytes_for
2000:40: replace + with - in bytes_for
2008:5: replace done_for -> Option<Vec<Done>> with None
2008:5: replace done_for -> Option<Vec<Done>> with Some(vec![])
2014:16: delete ! in done_for
2039:5: replace tip_in -> Option<sv_report::hook::Tip> with None
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/hook_record.rs`, and see that no test goes red. Then either write the test that does, in a
sibling test file, or say here why the change makes no difference. Start with the lines that decide what a record says
of a claim. The next weekly run shows what is left.
