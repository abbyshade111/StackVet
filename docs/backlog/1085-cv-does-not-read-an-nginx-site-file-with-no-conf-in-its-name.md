# cv does not read an nginx site file with no .conf in its name

**Status:** open

**Found,** 31 December 2026, by the session that built backlog 1082. Debian and Ubuntu keep a site in `sites-available/default` and `sites-enabled/default`, with no `.conf`, and nginx's own settings include `/etc/nginx/sites-enabled/*`. `cv` reads a file in those
folders only when its name ends in `.conf` (`crates/cv-rules/src/nginx.rs`, `is_nginx`), so the site is not read, and the report does not say that a file was left.

**Checked:** a `sites-enabled/default` with `ssl_protocols TLSv1;` and `server_tokens on;` gives no finding. The same file named `site.conf` gives two. Since backlog 1082 the `include` is named as read past where no file here answers it, and nothing more is said.

**A second fault beside it.** `cv` matches an `include` by the file's name alone, so `/etc/nginx/sites-enabled/*` is answered by any other nginx file in the folder, such as `snippets/ssl.conf`, and the `include` is then not named either.

**What to do.** Read every file in `sites-available/` and `sites-enabled/` that parses as nginx's, whatever its name, and say so of one that does not. Match an `include` by the last folder of its path as well as the name, where a file here is in a folder of that name.
A folder can hold the same site in both places: one of them is often a link, which `cv` does not follow, so count it once.
