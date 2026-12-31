# cv does not read an nginx site file with no .conf in its name

**Status:** done, 2026-12-31

**Found,** 31 December 2026, by the session that built backlog 1082. Debian and Ubuntu keep a site in `sites-available/default` and `sites-enabled/default`, with no `.conf`, and nginx's own settings include `/etc/nginx/sites-enabled/*`. `cv` reads a file in those
folders only when its name ends in `.conf` (`crates/cv-rules/src/nginx.rs`, `is_nginx`), so the site is not read, and the report does not say that a file was left.

**Checked:** a `sites-enabled/default` with `ssl_protocols TLSv1;` and `server_tokens on;` gives no finding. The same file named `site.conf` gives two. Since backlog 1082 the `include` is named as read past where no file here answers it, and nothing more is said.

**A second fault beside it.** `cv` matches an `include` by the file's name alone, so `/etc/nginx/sites-enabled/*` is answered by any other nginx file in the folder, such as `snippets/ssl.conf`, and the `include` is then not named either.

**What to do.** Read every file in `sites-available/` and `sites-enabled/` that parses as nginx's, whatever its name, and say so of one that does not. Match an `include` by the last folder of its path as well as the name, where a file here is in a folder of that name.
A folder can hold the same site in both places: one of them is often a link, which `cv` does not follow, so count it once.

**Two worse faults, found when it was claimed,** each tried with `cv check` on 31 December 2026:

- **A wrong finding on Ubuntu's own `nginx.conf`.** Its second line includes `/etc/nginx/modules-enabled/*.conf`, outside `http`. `cv` takes any site file here as the answer, reads the site as if it were outside `http`, and says that nginx sends its version when `http` has `server_tokens off;`.
- **Two apps hide each other.** Where a folder holds two `nginx.conf`, each including `/etc/nginx/conf.d/*.conf`, each is taken as a part of the other, so neither is judged: `server_tokens on;` in both gives no finding and no word of it.

**What nginx loads,** by running 1.24.0: `sites-enabled/*` brings in every file but those whose names begin with a dot, a backup (`default~`, `shop.bak`) and a link among them.

**Built, 31 December 2026.** A site is read whatever its name, an `include` is answered by the folder it names, and both worse faults are gone. ADR-157's entry of this date has the rules, and what a run of 7,760 random folders against the real nginx showed.

- **Going further than asked:** a file only taken for the one an `include` means can no longer earn a credit. The comparison with nginx found that it did.
- **Still not told apart:** a site in `sites-available/` that nothing enables is judged as one that is.
