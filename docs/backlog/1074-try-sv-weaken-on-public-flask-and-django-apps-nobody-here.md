# Try sv weaken on public Flask and Django apps nobody here wrote

**Status:** claimed by oscal-lasting-ids session, 31 December 2026

**Why.** `sv weaken` (backlog 1056, ADR-190) was tried on two small apps written by the session that built it, and all 24 pages did what had been predicted. That shows the method works, and nothing of how often a real app's
sign-in check comes out cleanly, how often its address is put together rightly from `include(...)` and `url_prefix=`, or whether its tests run in the container at all.

**What to do.** Choose a few public Flask and Django apps with tests, and ask the owner before downloading each, with its source and size. Write down beforehand what each page is expected to do. Count how many pages are found, tried, passed over
and why, and how each ends. If most real pages are passed over or end in "could not tell", say so in ADR-190 and to the owner before Express is built.

**One thing seen already:** packages an app keeps in its own tree (`vendor/django/...`) were read as the app's own code, and one of Django's pages was listed as "not tried".

**How the apps are chosen,** written down on 31 December 2026 before any was looked at:

- Two Flask apps and two Django apps, from GitHub's own search by topic and language, taken in order of stars. The first two of each kind that meet the rest are the ones; every one passed over before them is listed here with the reason.
- An app a person would run, not a library, a template, a tutorial, or an app made to be insecure, with a license that allows its use.
- Tests of its own in Python, and at least three pages with a sign-in check written on them by a name `sv weaken` knows. Whether those checks come out cleanly is not asked: that is what is being tried.
- Able to run in one container with a database `sv` can start, or none.

An app that meets these and then cannot be started, or whose tests do not pass there, stays in the results as that. None is swapped for one that does better.

**What was chosen, and what was passed over first,** 31 December 2026, by GitHub's stars that day:

- Flask: SimpleLogin v4.85.4 and FlaskBB v3.0.1. Before them, no page check by a name `sv weaken` knows: Superset (which has its own), Trape, CTFd, ProxyPool, RedInk, UltraRAG, telegram_media_downloader, nginx-ui, sqlite-web,
  nyaa, and OpenAlgo. FractalCore's license is too restrictive. The rest above them are libraries, templates, tutorials, or courses.
- Django: JumpServer v5.3.0 and NetBox v4.7.8. Before them, paperless-ngx has one such page, and Sentry needs services `sv` cannot start. The rest are libraries or frameworks.

**Read, not run, the same day.** 12 of 116 sign-in checks could be tried, and after the changes that called for, 63. The numbers, and why the second is no measurement, are in ADR-190, "Later, 31 December 2026".

**Two apps not seen before, for a fair count of the changed command.** Flask: DockFlare v3.1.7. Before it, kamiFaka, Indico, Traefik Manager, and arxiv-sanity-lite have fewer than three page checks by a name `sv weaken` knows. Django:
Healthchecks v5.1, the next after NetBox. 52 of 179 could be tried, 16 were listed at a wrong address, and none was missed without a word (ADR-190).

**Done after that:** a list of addresses given to `include(...)` by name, which was all 16 wrong addresses in Healthchecks.

**Left to do:**

- A Flask route written as an empty string (`@bp.route('')`), which is the blueprint's own address. It is named as on no page now.
- Addresses kept in a file with another name than `urls.py`, as in JumpServer.
- Healthchecks was started and tried on 31 December 2026: 11 of its 22 pages got an answer, and no test noticed for 9 (ADR-190). A Flask app has not been started yet.
- Seen in that run: a view with `@require_POST` or `@require_http_methods(["POST"])` is listed as one to try, and only takes a form. It belongs among those passed over for that.
- Seen in that run: a page that is not there is said to be "no such page: sv may have its address wrong", when all nine addresses were right and the pages were switched off. The words should give both reasons.
- Seen in that run: "your tests do not pass on the app as it is" does not say what the tests printed last, which was the only clue when they had not started at all.
