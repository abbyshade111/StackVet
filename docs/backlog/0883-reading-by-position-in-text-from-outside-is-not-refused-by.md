# Reading by position in text from outside is not refused by the compiler

**Status:** partly done: the compiler's rule in the other crates: about 1,565 places, none known to crash

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 6). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it flags hundreds of lines
and wants doing one reader at a time.

**What happens.** Backlog 0914 made `unwrap()` outside tests a build error. Indexing (`text[a..b]`, `parts[2]`) can
stop the program the same way, on text an app or a tool wrote.

**What to do.** Turn on clippy's `indexing_slicing` for the readers of outside text first (`sv-yaml`, `av-record`'s
transcript and pass-through readers, `cv-rules`' units), fixing each with `get`.

**Built, in part,** on 1 January 2027. The compiler refuses reading by position, in text and in lists (clippy's `string_slice` and `indexing_slicing`), in all of `cv-rules`, `sv-yaml`, `sv-manifest`, and `sv-core`, and in `av-record`'s transcript, pass-through, and proxy readers. A test holds the list, so none comes off it unseen.

- **Two of the 203 places in `cv-rules` could really be reached.** Both are files that stop in the middle. A `config/app.php` with nothing after `'debug' =>`, and a Terraform file that ends inside a name's bracket, each ended `cv` with no report. They were found by running `cv` over 790,000 damaged copies of the files its own tests write, and not by reading.
- **Nothing else changed.** Before and after gave the same answer on 360,000 folders, but for the 13 that had crashed, and on 800,000 records for `av`.
- **Two tests hold it.** One cuts twelve kinds of file short at every letter. The other is a folder in the set all three programs are held to.

**What remains.** About 1,640 places: `sv-check` 761, the rest of `av-record`, `sv-cli`, `sv-report`, `sv-scan`, `cv-live`, `sv-run`, `cv-cli`, `av-cli`, and `sv-frameworks`. Damage the files first, since that is what found the two here; the compiler's list is for keeping it so. Many of those places only look a name up in JSON, which answers with nothing when it is not there and cannot crash.

**Built, in part, a second time,** on 1 January 2027: `sv`'s own readers, gone through for what can really go wrong, and the rule turned on in all of `sv-scan`, which reads every file first.

- **Three faults, each from a letter outside English,** which takes two to four bytes in a file. `sv` looked 400 bytes past the command that starts an AI tool's server, and where that fell inside a letter the whole configuration check was lost (the report said so). Looking 400 bytes back, it saw nothing instead and said nothing: a link to a server on another computer over plain HTTP was missed. And a Java version left half-written, `[1.0` and then such a letter, lost the reading of the app's languages and packages.
- **The second was found by reading, and no damaged file would have shown it,** since nothing crashed.
- **The shared folders could not see such a crash.** `sv` goes on without a check that crashed and ends with the same code as for a file it could not read. The judge now looks for the words too.
- **How it was looked for.** 60,000 whole reports over damaged files; 650,000 damaged texts given to the readers of other programs' output; `sv`'s own tests run 14 times with the app's answers damaged and up to 14 with the files it reads damaged; and every place that steps a fixed number of letters, read. Old and new give the same report on 20,000 folders.

**What remains.** About 1,565 places in the other crates, none known to crash. The one thing left is the compiler's rule, for the code written next.
