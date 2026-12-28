# A tool the AI can use to do something serious, with nobody asked first (28 December 2026)


AISVS C9.2.1, level 1, asks that an app stop before a privileged, high-impact, or irreversible action until a person has
said yes. Nothing in StackVet spoke to it (backlog 0895). `ast.ai-tool-acts-unasked`, in
`crates/sv-check/src/ai_actions.rs`, reads the code and finds one way of failing it: a function the app hands its model
that does something serious, with nothing on the way to it that asks a person.

- **It finds, and never credits.** A pause in the code may be skipped, answered by the wrong person, or not checked, and
  a tool in no shape this knows is not seen. So finding nothing says nothing, and the check by hand for C9.2.1 stays.
- **What counts as serious** is short on purpose: a message sent, money moved, something deleted, or a command whose
  program is decided while the app runs. Each is known by the call that does it. Changing a record is left out: most
  tools change something, and a list of every one of them would be read by nobody.
- **Whose doing it is matters.** Published agents, read while this was built, are full of tools that clear up their own
  old files and start a program they chose themselves. So a file deleted or a command run counts only when what the
  model passed in decides which file, or which program, and that is followed argument by argument through the variables
  and functions that hand it on.
- **The app's own functions are followed two calls down,** and only when the text says which function is meant: one in
  the same file, or the only one of its name that the file imports.
- **An argument called `confirmed` is not a person's yes.** The model fills in a tool's arguments, so it can say yes on
  its own. The finding says so when it sees one, since it is what an AI coding tool writes when asked for a confirmation.
- **An app that pauses somewhere else is not assessed, rather than reported or passed.** LangGraph's `interrupt_before`,
  and a question asked in the code that runs the model's tool calls, may cover every tool or one of them, and the text
  does not say which. The report names the tools and asks for them to be tried by hand.

It was tried on 27 published packages: agent libraries, their examples, and agents people run. It reported nine tools in
two of them, and reading each one's code shows all nine are right: five send an email or a chat message, and four
delete a workbook, a feed, or a stored memory the model names, with nobody asked. Four more packages pause for a person
elsewhere, and were said to be not assessed. How many tools it missed was not counted. On the largest, with more than
a thousand files, it takes a few seconds.

How it is held: a test for each way a tool is given to a model and each kind of action, in Python and JavaScript, and a
set of tests made to fool it, where something looks like asking and is not (`crates/sv-check/src/ai_actions/tests.rs`).
What it cannot show is whether the pause works. That takes the running app, which is backlog 1014.
