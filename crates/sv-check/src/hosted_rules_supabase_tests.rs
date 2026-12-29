//! Backlog 0888: Supabase policies that let everybody, or everybody signed in, reach every row; public storage buckets;
//! and migrations read in the order they run, so a later one that puts a policy right is seen to.

use super::unread_tests::{found, report_of};
use super::*;

const NOTES: &str = "create table notes (id int primary key, user_id uuid references auth.users(id), body text);\n\
     alter table notes enable row level security;\n";
const PRICES: &str = "create table prices (id int primary key, amount int);\n\
     alter table prices enable row level security;\n";
const PROFILES: &str = "create table profiles (\n  id uuid references auth.users not null primary key,\n  \
     full_name text,\n  phone text,\n  constraint short check (char_length(full_name) < 99)\n);\n\
     alter table profiles enable row level security;\n";

fn after(files: &[&str]) -> ConfigReport {
    let named: Vec<(String, &str)> = files
        .iter()
        .enumerate()
        .map(|(n, text)| (format!("supabase/migrations/{n}_step.sql"), *text))
        .collect();
    let named: Vec<(&str, &str)> = named.iter().map(|(n, t)| (n.as_str(), *t)).collect();
    report_of(&named)
}

#[test]
fn a_policy_that_asks_only_for_a_sign_in_is_found_in_each_way_it_is_written() {
    for policy in [
        "for all using (auth.uid() is not null)",
        "using (auth.role() = 'authenticated')",
        "for update using ((select auth.uid()) is not null)",
        "for delete to authenticated using ( ( SELECT auth.uid() AS uid ) IS NOT NULL )",
        "for update using (auth.role()::text = 'authenticated'::text) with check (auth.uid() = user_id)",
        "for all using (auth.jwt() ->> 'role' = 'authenticated')",
        "for all using (auth.uid() = user_id or auth.uid() is not null)",
    ] {
        let report = after(&[NOTES, &format!("create policy \"p\" on notes {policy};\n")]);
        assert_eq!(found(&report), [POLICY_ANY_SIGNED_IN], "{policy}");
        let f = &report.findings[0];
        assert_eq!(
            (f.severity, f.confidence),
            (Severity::High, Confidence::High)
        );
        assert!(f.title.contains("`p` on `notes`"), "{}", f.title);
        assert_eq!(f.requirement_ids, ["V8.2.2"]);
    }
}

#[test]
fn a_policy_that_ties_the_row_to_the_person_draws_nothing() {
    for policy in [
        "for select using (auth.uid() = user_id)",
        "for select using ((select auth.uid()) = user_id)",
        "for all using (auth.uid() is not null and auth.uid() = user_id)",
        "for select using (exists (select 1 from members where members.id = auth.uid() or auth.uid() is not null))",
        "for select using (body = ' or auth.uid() is not null or ')",
        "for insert with check (auth.uid() is not null)",
        "for all to service_role using (true) with check (true)",
        "for select to service_role using (true)",
        "for select to reporting using (true)",
        "for select using (auth.role() = 'service_role')",
    ] {
        let report = after(&[NOTES, &format!("create policy \"p\" on notes {policy};\n")]);
        assert!(
            found(&report).is_empty(),
            "{policy}: {:#?}",
            report.findings
        );
        assert!(
            report.not_assessed.is_empty(),
            "{policy}: {:?}",
            report.not_assessed
        );
    }
}

#[test]
fn a_policy_that_lets_everybody_read_is_a_finding_only_where_the_columns_are_somebodys() {
    let read = |table: &str, on: &str, to: &str| {
        after(&[
            table,
            &format!("create policy \"Read\" on public.{on} for select {to} using (true);\n"),
        ])
    };
    // Personal by name: likely.
    let people = read(PROFILES, "profiles", "");
    assert_eq!(found(&people), [POLICY_READS_ALL]);
    assert_eq!(people.findings[0].confidence, Confidence::Medium);
    let said = &people.findings[0].description;
    assert!(said.contains("`full_name` and `phone`"), "{said}");
    assert!(people.not_assessed.is_empty());
    // Whose they are, and nothing more: possible, and it says how a public page is answered.
    let owned = read(NOTES, "notes", "");
    assert_eq!(found(&owned), [POLICY_READS_ALL]);
    assert_eq!(owned.findings[0].confidence, Confidence::Low);
    assert!(owned.findings[0].description.contains("false alarm"));
    // The same, for anybody with an account.
    assert_eq!(
        found(&read(NOTES, "notes", "to authenticated")),
        [POLICY_ANY_SIGNED_IN]
    );
    // A price list: not a finding, and not passed over either.
    for (to, id) in [
        ("", POLICY_READS_ALL),
        ("to authenticated", POLICY_ANY_SIGNED_IN),
    ] {
        let prices = read(PRICES, "prices", to);
        assert!(found(&prices).is_empty(), "{:#?}", prices.findings);
        let [(said_by, why)] = prices.not_assessed.as_slice() else {
            panic!("one line: {:?}", prices.not_assessed);
        };
        assert_eq!(said_by, id);
        assert!(why.contains("`Read` on `public.prices`"), "{why}");
    }
    // A table no migration makes has columns nobody can see here.
    let unseen = read("", "elsewhere", "");
    assert!(found(&unseen).is_empty());
    assert_eq!(unseen.not_assessed.len(), 1);
}

#[test]
fn a_table_of_places_is_not_taken_for_one_of_people() {
    let zones = "create table zones (id int, postal_code text, city text);\n\
                 alter table zones enable row level security;\n\
                 create policy \"Read\" on zones for select using (true);\n";
    let report = after(&[zones]);
    assert!(found(&report).is_empty(), "{:#?}", report.findings);
    assert_eq!(report.not_assessed.len(), 1);
    // With somebody's name beside it, it is one of people.
    let with_name = after(&[zones, "alter table zones add column full_name text;\n"]);
    assert_eq!(found(&with_name), [POLICY_READS_ALL]);
}

#[test]
fn a_column_added_later_counts() {
    let policy = "create policy \"Read\" on prices for select using (true);\n";
    assert!(found(&after(&[PRICES, policy])).is_empty());
    let added = "alter table public.prices add column amount_due int, add column if not exists email text;\n";
    assert_eq!(found(&after(&[PRICES, policy, added])), [POLICY_READS_ALL]);
}

#[test]
fn a_later_migration_that_puts_a_policy_right_is_seen_to() {
    let open = "create policy \"Edit it\" on notes for update using (true);\n";
    // The setup: on its own it is a finding.
    assert_eq!(found(&after(&[NOTES, open])), [POLICY_ALLOWS_ALL]);
    let own = "create policy \"Edit it\" on notes for update using (auth.uid() = user_id);\n";
    for right in [
        "drop policy \"Edit it\" on notes;\n".to_owned(),
        format!("drop policy if exists \"Edit it\" on public.notes;\n{own}"),
        "alter policy \"Edit it\" on notes using (auth.uid() = user_id);\n".to_owned(),
        "drop table if exists notes cascade;\n".to_owned(),
    ] {
        let report = after(&[NOTES, open, &right]);
        assert!(found(&report).is_empty(), "{right}: {:#?}", report.findings);
    }
    for not in [
        // Another policy, and the same name on another table.
        "drop policy \"Edit\" on notes;\n",
        "drop policy \"Edit it\" on prices;\n",
        "alter policy \"Edit it\" on notes to authenticated;\n",
        "-- drop policy \"Edit it\" on notes;\n",
    ] {
        assert_eq!(
            found(&after(&[NOTES, open, not])),
            [POLICY_ALLOWS_ALL],
            "{not}"
        );
    }
    // Dropped before it is made is not dropped after.
    let again = format!("drop policy if exists \"Edit it\" on notes;\n{open}");
    assert_eq!(found(&after(&[NOTES, &again])), [POLICY_ALLOWS_ALL]);
    // Renamed, it is still the same policy.
    let renamed = "alter policy \"Edit it\" on notes rename to \"Change it\";\n";
    let report = after(&[NOTES, open, renamed]);
    assert!(report.findings[0].title.contains("`Change it` on `notes`"));
    // Put right and then undone.
    let undone = after(&[
        NOTES,
        own,
        "alter policy \"Edit it\" on notes using (true);\n",
    ]);
    assert_eq!(found(&undone), [POLICY_ALLOWS_ALL]);
    assert_eq!(
        undone.findings[0].location.file,
        "supabase/migrations/2_step.sql"
    );
}

#[test]
fn row_level_security_switched_off_later_is_found_and_a_dropped_table_is_not() {
    let off = "alter table notes disable row level security;\n";
    let report = after(&[NOTES, off]);
    assert_eq!(found(&report), [TABLE_WITHOUT_RLS]);
    let said = &report.findings[0].description;
    assert!(
        said.contains("`supabase/migrations/1_step.sql` line 1 switches"),
        "{said}"
    );
    assert!(
        found(&after(&[
            NOTES,
            off,
            "alter table notes enable row level security;\n"
        ]))
        .is_empty()
    );
    let bare = "create table notes (id int);\n";
    assert_eq!(found(&after(&[bare])), [TABLE_WITHOUT_RLS]);
    assert!(found(&after(&[bare, "drop table prices, public.notes;\n"])).is_empty());
    // Made again after it was dropped, it has none until that is switched on again.
    assert_eq!(
        found(&after(&[NOTES, "drop table notes;\n", bare])),
        [TABLE_WITHOUT_RLS]
    );
}

#[test]
fn two_projects_in_one_folder_are_not_mixed() {
    let bare = "create table notes (id int);\n";
    let report = report_of(&[
        ("one/supabase/migrations/1.sql", NOTES),
        ("two/supabase/migrations/1.sql", bare),
    ]);
    assert_eq!(found(&report), [TABLE_WITHOUT_RLS]);
    assert_eq!(
        report.findings[0].location.file,
        "two/supabase/migrations/1.sql"
    );
}

#[test]
fn a_comment_with_letters_outside_ascii_moves_nothing() {
    let sql = "-- caf\u{e9} \u{1f512}\ncreate table notes (id int);\n-- the end";
    let report = after(&[sql]);
    assert_eq!(found(&report), [TABLE_WITHOUT_RLS]);
    assert_eq!(report.findings[0].location.line, 2);
}

#[test]
fn a_public_bucket_that_sounds_private_is_found_wherever_it_is_made() {
    let insert = "insert into storage.buckets (id, name, public) values ('avatars', 'avatars', false), \
                  ('user-documents', 'user-documents', true)\non conflict (id) do nothing;\n";
    let by_sql = after(&[insert]);
    assert_eq!(found(&by_sql), [PUBLIC_BUCKET]);
    assert!(by_sql.findings[0].title.contains("`user-documents`"));
    assert!(by_sql.not_assessed.is_empty(), "{:?}", by_sql.not_assessed);

    let config = "[storage]\nenabled = true\n[storage.buckets.invoices]\n# public = false\npublic = true\n[auth]\npublic = true\n";
    let by_config = report_of(&[("supabase/config.toml", config)]);
    assert_eq!(found(&by_config), [PUBLIC_BUCKET]);
    assert_eq!(by_config.findings[0].location.line, 5);

    let code = "await supabase.storage.createBucket('medical_records', {\n  public: true,\n})\n";
    let by_code = report_of(&[("src/setup.ts", code), ("supabase/config.toml", config)]);
    assert_eq!(found(&by_code), [PUBLIC_BUCKET; 2]);

    // Each once, and one that is private after every migration is not one.
    let twice = report_of(&[
        ("supabase/config.toml", config),
        (
            "src/setup.ts",
            "s.storage.createBucket('invoices', { public: true })\n",
        ),
    ]);
    assert_eq!(found(&twice), [PUBLIC_BUCKET]);
    for private in [
        "update storage.buckets\nset public = false\nwhere id = 'user-documents';\n",
        "update storage.buckets set public = false;\n",
        "delete from storage.buckets where id = 'user-documents';\n",
    ] {
        assert!(found(&after(&[insert, private])).is_empty(), "{private}");
    }
    let other = "update storage.buckets set public = false where id = 'avatars';\n";
    assert_eq!(found(&after(&[insert, other])), [PUBLIC_BUCKET]);
    for not in [
        "s.storage.createBucket('invoices', { public: false })\n",
        "s.storage.createBucket('invoices')\n",
        "// s.storage.createBucket('invoices', { public: true })\n",
    ] {
        assert!(
            found(&report_of(&[("src/setup.ts", not)])).is_empty(),
            "{not}"
        );
    }
    // Test code makes buckets of its own, and a file in another language is not read for this.
    let made = "s.storage.createBucket('invoices', { public: true })\n";
    assert_eq!(
        found(&report_of(&[("src/setup.ts", made)])),
        [PUBLIC_BUCKET],
        "the setup: the same line in the app's own code is found"
    );
    for elsewhere in ["tests/setup.test.ts", "tools/setup.py"] {
        assert!(
            found(&report_of(&[(elsewhere, made)])).is_empty(),
            "{elsewhere}"
        );
    }
}

#[test]
fn a_public_bucket_whose_name_says_nothing_is_asked_about() {
    let report = after(&[
        "insert into storage.buckets (id, name, public) values ('avatars', 'avatars', true);\n",
    ]);
    assert!(found(&report).is_empty(), "{:#?}", report.findings);
    let [(id, why)] = report.not_assessed.as_slice() else {
        panic!("one line: {:?}", report.not_assessed);
    };
    assert_eq!(id, PUBLIC_BUCKET);
    assert!(why.contains("`avatars`"), "{why}");
}

#[test]
fn a_file_of_quotes_that_never_close_is_read_in_a_moment() {
    let mut sql = String::from("select '\n");
    for _ in 0..20_000 {
        sql.push_str("create policy \" on notes using ((((;\n");
    }
    let began = std::time::Instant::now();
    let report = after(&[&sql]);
    assert!(report.passed.is_empty());
    assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
}
