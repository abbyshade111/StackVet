# stackvet.dev overhauled: current facts, shorter pages, and fewer tabs

**Status:** claimed by cloud session funny-thompson, 25 December 2026

**Asked for** by the owner on 25 December 2026: "do an overhaul of the whole StackVet website - update the
information, consolidate so there aren't so many tabs, make sure the content is accurate and approachable".

**What is wrong today.** The menu at the top of every page has nine entries and wraps onto two lines. The ConfigVet
page says things that stopped being true as `cv` was built on (it says there are no report pages and no reading of
two layers together, and that `cv` writes one file). The AgentVet page is close to 4,000 words. Each page's opening
note still says "nothing here is live", and the site has been live since November.

**What to do,** in two parts, because the menu is drawn by `tools/website.py`, which is a code-owned file a cloud
session does not open a pull request for:

1. **The pages' words.** Every claim on every page checked against `main`, the out-of-date ones corrected, and the
   long pages shortened and put in plainer words, with their detail kept in the guide they link to. Only files
   under `docs/website/` and `docs/`, and the tests that read them.
   **Part status:** done, 25 December 2026
2. **Fewer tabs.** The menu cut to the pages a visitor is looking for, with the rest reached from the page they
   belong to and from the foot of every page. This changes `tools/website.py`, so it is pushed as a branch for the
   owner, or a session on the owner's Mac, to open.
   **Part status:** open

The site is published only when the owner starts the Site workflow, so nothing here changes stackvet.dev by itself.
