# What AgentVet (`av`) trusts, and what it does not

This page is for whoever relies on an AgentVet report about an AI coding tool. It says who could have changed each thing the report rests on, and what the report cannot show because of it. What each part of the report says is in [`AGENTVET.md`](AGENTVET.md), and every
connection `av` can open is in [the fence](ARCHITECTURE.md#the-fence-what-can-reach-the-internet-and-what-turns-it-on).

**In short:** the tool being watched runs as you, so it can change almost everything `av` reads. An AgentVet report helps you see what an ordinary tool did. It is not proof against a tool that set out to hide something.

## What it reads, and who else can write there

| What it reads | Where it is | Could the tool change it? | What would show that |
|---|---|---|---|
| The build-loop record: each time the tool asked StackVet something | In the app's folder, where the tool works | Yes | The chain between its lines, the notes StackVet keeps outside the folder, and your checkpoints |
| The hook record (`--hook-record`): commands run and files written | Outside the app's folder | Yes, if it can write outside the folder. It could also take out the hook, and then nothing is written | The chain, and your checkpoints |
| The pass-through's record (`--proxy-record`): calls to other tool servers | Outside the app's folder | Yes, the same way. It could also call a server without going through `av proxy` | The chain, and your checkpoints |
| Git's history | In the app's folder | Yes. History can be rewritten, and a commit's author, message, and time are whatever its maker wrote | Nothing in `av` |
| A transcript (`--transcript`): what the tool wrote to you | In the tool's own folder | Yes. It is the tool's own file | Nothing. It is the weakest of the five |
| The task file, `agentvet.toml`: what you allowed | In the app's folder | Yes, and it could write one itself | Your signature on it, made with `av checkpoint <folder> --task-file` |

**What each safeguard is worth:**

- **The chain** ties each line to the one before it, so a changed line shows. It has no key, so a tool could write the whole record again with a new chain that checks out.
- **The notes** catch that for the build-loop record, when the tool can write only inside the app's folder. A tool that can write anywhere you can could change the notes too.
- **A checkpoint** is your signature on how far a record had got. If the signed lines were later changed or cut, the report says so. The tool cannot make that signature when your key has a passphrase. Without one, it could.
- **A checkpoint can be deleted.** The list of them is an ordinary file. With it gone, the report says "no checkpoint", as if you had never made one. **Write down when you sign one,** somewhere the tool cannot reach, and compare that with the report.

## What it runs

- **`av report` runs only git,** to read the app's history. It asks no remote and fetches nothing.
- **`av proxy` starts one program,** the tool server you name, and passes on what each side says as it came. What that server does is its own affair.
- **Nothing here stops the tool.** `av` reports. It blocks no action.

## What it connects to

- **`av report`, `av verify`, and `av checkpoint` connect to nothing.**
- **`av proxy --to` connects only to an address on your own computer,** the one you type.
- **`av report` writes nothing** unless you give it `--out`, and then only into a folder outside the app's.

## What follows when you read a report

- **Look at the checkpoint lines first.** Signed lines that still stand are the strongest evidence in the report. Anything after them, and any record with no checkpoint, rests on nobody having rewritten it.
- **A signed line was not changed after you signed it.** That does not show it was true when it was written. A checkpoint made after a record was rewritten signs the rewritten record.
- **An empty section is not a clean one.** It can mean that nothing happened, that the hook was not there, or that you did not ask for that record. "Not looked at", at the end of every report, says which records were left out.
- **A claim the record contradicts is worth asking about. A claim the record supports is not proved,** since the tool could have written both.
- **The report's seal shows less than it seems to.** The key for it is a file that anything running as you can read, the tool included. It shows the report was not changed by accident, and cannot show that the tool did not change it and seal it again.

**To make a report worth more:** give your signing key a passphrase, sign checkpoints as the work goes on and not only at the end, keep the hook's settings where the tool cannot change them, and let the tool write only inside the app's folder.
