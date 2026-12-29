//! Backlog 1018: a Supabase policy on stored files that names only the bucket, the policies written `as restrictive` that
//! take away from it, tables that are renamed, tables written in `supabase/schemas/`, and the Realtime Database's test
//! mode.

use super::unread_tests::{found, report_of};
use super::*;

fn after(files: &[&str]) -> ConfigReport {
    let named: Vec<(String, &str)> = files
        .iter()
        .enumerate()
        .map(|(n, text)| (format!("supabase/migrations/{n}_step.sql"), *text))
        .collect();
    let named: Vec<(&str, &str)> = named.iter().map(|(n, t)| (n.as_str(), *t)).collect();
    report_of(&named)
}

fn on_files(policy: &str) -> ConfigReport {
    after(&[&format!(
        "create policy \"p\" on storage.objects {policy};\n"
    )])
}

/// The one not-assessed line, which must be there.
fn only_line(report: &ConfigReport) -> (&str, &str) {
    assert!(found(report).is_empty(), "{:#?}", report.findings);
    let [(id, why)] = report.not_assessed.as_slice() else {
        panic!("one line: {:?}", report.not_assessed);
    };
    (id, why)
}

const PRIVATE_BUCKET: &str =
    "insert into storage.buckets (id, name, public) values ('things', 'things', false);\n";

#[test]
fn a_policy_that_lets_files_be_changed_and_names_only_the_bucket_is_found() {
    for (policy, id) in [
        ("for delete using (bucket_id = 'photos')", POLICY_ALLOWS_ALL),
        (
            "for delete to authenticated using (bucket_id = 'photos')",
            POLICY_ALLOWS_ALL,
        ),
        (
            "for update using (((bucket_id = 'photos'::text)))",
            POLICY_ALLOWS_ALL,
        ),
        (
            "for all using (bucket_id = 'photos') with check (bucket_id = 'photos')",
            POLICY_ALLOWS_ALL,
        ),
        ("for all using ('photos' = bucket_id)", POLICY_ALLOWS_ALL),
        (
            "for all using (bucket_id in ('photos', 'films'))",
            POLICY_ALLOWS_ALL,
        ),
        (
            "for all using (bucket_id = any (array['photos'::text, 'films'::text]))",
            POLICY_ALLOWS_ALL,
        ),
        (
            "for all using (bucket_id = 'photos' or auth.uid() = owner)",
            POLICY_ALLOWS_ALL,
        ),
        (
            "for delete using (bucket_id = 'photos' and auth.uid() is not null)",
            POLICY_ANY_SIGNED_IN,
        ),
        (
            "for update using (bucket_id = 'photos' and (select auth.role()) = 'authenticated')",
            POLICY_ANY_SIGNED_IN,
        ),
    ] {
        let report = on_files(policy);
        assert_eq!(found(&report), [id], "{policy}");
        let f = &report.findings[0];
        assert_eq!(
            (f.severity, f.confidence),
            (Severity::High, Confidence::High),
            "{policy}"
        );
        assert!(f.title.contains("`p` on `storage.objects`"), "{}", f.title);
        assert!(
            f.description.contains("the storage bucket"),
            "{}",
            f.description
        );
        assert!(f.description.contains("`photos`"), "{}", f.description);
        assert!(!f.description.contains("is `true`"), "{}", f.description);
        assert!(!f.description.contains("row"), "{}", f.description);
        assert!(f.fix.contains("storage.foldername(name)"), "{}", f.fix);
        assert!(report.not_assessed.is_empty(), "{:?}", report.not_assessed);
    }
}

#[test]
fn a_dump_that_writes_every_name_in_quotes_is_read_the_same() {
    let dump = |condition: &str| {
        after(&[&format!(
            "CREATE POLICY \"p\" ON \"storage\".\"objects\" FOR DELETE TO \"authenticated\" USING ({condition});\n"
        )])
    };
    assert_eq!(
        found(&dump("(\"bucket_id\" = 'photos'::\"text\")")),
        [POLICY_ALLOWS_ALL]
    );
    assert_eq!(
        found(&dump(
            "((\"bucket_id\" = 'photos'::\"text\") AND (\"auth\".\"uid\"() IS NOT NULL))"
        )),
        [POLICY_ANY_SIGNED_IN]
    );
    let careful =
        dump("((\"bucket_id\" = 'photos'::\"text\") AND (\"auth\".\"uid\"() = \"owner\"))");
    assert!(found(&careful).is_empty(), "{:#?}", careful.findings);
}

#[test]
fn a_policy_that_asks_whose_file_it_is_draws_nothing() {
    for policy in [
        "for all using (bucket_id = 'photos' and (storage.foldername(name))[1] = auth.uid()::text)",
        "for all using (bucket_id = 'photos' and auth.uid() = owner)",
        "for delete using (bucket_id = 'photos' and owner_id = (select auth.uid()::text))",
        "for delete using (bucket_id = 'photos' and public.may_delete(name))",
        "for delete using (bucket_id = 'photos' and auth.uid() is not null and owner = auth.uid())",
        // Built to look like a name of a bucket and no more: more is asked, or it is not a bucket's name.
        "for delete using (bucket_id = 'photos' || auth.uid()::text)",
        "for delete using (bucket_id = auth.uid()::text)",
        "for delete using (name = 'bucket_id = ''photos''')",
        "for delete using (bucket_id = 'photos' and bucket_id = 'films')",
        "for delete using (bucket_id in (select id from my_buckets where person = auth.uid()))",
        "for insert to authenticated with check (bucket_id = 'photos')",
        "for all to service_role using (bucket_id = 'photos')",
        "for delete to reporting using (bucket_id = 'photos')",
    ] {
        let report = on_files(policy);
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
    // A column called `bucket_id` in a table of the app's own is no storage bucket.
    let own = after(&[
        "create table things (id int, bucket_id text);\nalter table things enable row level security;\n\
         create policy \"p\" on things for delete using (bucket_id = 'photos');\n",
    ]);
    assert!(found(&own).is_empty(), "{:#?}", own.findings);
}

#[test]
fn only_the_buckets_a_policy_is_not_careful_with_are_named() {
    let report = on_files(
        "for all using (bucket_id = 'open' or (bucket_id = 'mine' and auth.uid() = owner))",
    );
    assert_eq!(found(&report), [POLICY_ALLOWS_ALL]);
    let said = &report.findings[0].description;
    assert!(said.contains("the storage bucket `open`,"), "{said}");
    assert!(!said.contains("`mine`"), "{said}");
}

#[test]
fn reading_is_found_only_where_the_bucket_is_not_for_everybody() {
    // By its name.
    let report = on_files("for select using (bucket_id = 'invoices')");
    assert_eq!(found(&report), [POLICY_READS_ALL]);
    assert_eq!(report.findings[0].confidence, Confidence::Medium);
    let signed_in = on_files("for select to authenticated using (bucket_id = 'invoices')");
    assert_eq!(found(&signed_in), [POLICY_ANY_SIGNED_IN]);
    // Because a migration makes it private, whether it says so or leaves it out.
    let read = "create policy \"p\" on storage.objects for select using (bucket_id = 'things');\n";
    for made in [
        PRIVATE_BUCKET,
        "insert into storage.buckets (id, name) values ('things', 'things');\n",
        "insert into storage.buckets (id, name, public) values ('things', 'things', true);\n\
         update storage.buckets set public = false where id = 'things';\n",
        "insert into storage.buckets (id, name, public) values ('things', 'things', true);\n\
         update storage.buckets set public = false;\n",
    ] {
        let report = after(&[made, read]);
        assert_eq!(found(&report), [POLICY_READS_ALL], "{made}");
        assert_eq!(report.findings[0].confidence, Confidence::Low);
        assert!(
            report.findings[0].description.contains("private bucket"),
            "{}",
            report.findings[0].description
        );
    }
    // A bucket nothing is said of, and one that was private and has gone, are asked about.
    let gone = after(&[
        PRIVATE_BUCKET,
        "delete from storage.buckets where id = 'things';\n",
        read,
    ]);
    for report in [on_files("for select using (bucket_id = 'things')"), gone] {
        let (id, why) = only_line(&report);
        assert_eq!(id, POLICY_READS_ALL);
        assert!(why.contains("anybody, signed in or not,"), "{why}");
        assert!(why.contains("every file in a storage bucket"), "{why}");
    }
    let report = on_files("for select to authenticated using (bucket_id = 'things')");
    let (id, why) = only_line(&report);
    assert_eq!(id, POLICY_ANY_SIGNED_IN);
    assert!(why.contains("anybody who has signed in"), "{why}");
}

#[test]
fn the_files_of_a_public_bucket_are_said_of_the_bucket_and_not_of_the_policy() {
    let read =
        "create policy \"p\" on storage.objects for select using (bucket_id = 'invoices');\n";
    let made =
        "insert into storage.buckets (id, name, public) values ('invoices', 'invoices', true);\n";
    assert_eq!(found(&after(&[made, read])), [PUBLIC_BUCKET]);
    // Made public in the settings, or by the app's own code.
    for (file, text) in [
        (
            "supabase/config.toml",
            "[storage.buckets.invoices]\npublic = true\n",
        ),
        (
            "src/setup.ts",
            "s.storage.createBucket('invoices', { public: true })\n",
        ),
    ] {
        let report = report_of(&[("supabase/migrations/1_a.sql", read), (file, text)]);
        assert_eq!(found(&report), [PUBLIC_BUCKET], "{file}");
    }
    // Changing them is another matter: only a policy lets anybody do that.
    let change =
        "create policy \"p\" on storage.objects for delete using (bucket_id = 'invoices');\n";
    let report = after(&[made, change]);
    let mut ids = found(&report);
    ids.sort_unstable();
    let mut both = [PUBLIC_BUCKET, POLICY_ALLOWS_ALL];
    both.sort_unstable();
    assert_eq!(ids, both);
}

#[test]
fn a_check_of_true_on_stored_files_is_still_found() {
    let report = on_files(
        "for update using (bucket_id = 'photos' and owner = auth.uid()) with check (true)",
    );
    assert_eq!(found(&report), [POLICY_ALLOWS_ALL]);
}

#[test]
fn a_restrictive_policy_lets_nobody_in_and_what_it_leaves_is_not_worked_out() {
    let open = "create policy \"p\" on storage.objects for delete using (bucket_id = 'photos');\n";
    let restrictive = |rest: &str| {
        after(&[
            open,
            &format!("create policy \"r\" on storage.objects as restrictive {rest};\n"),
        ])
    };
    // By itself it lets nobody in, whatever it asks.
    let alone = on_files("as restrictive for all to public using (true)");
    assert!(found(&alone).is_empty() && alone.not_assessed.is_empty());
    for narrows in [
        "for delete to public using (bucket_id <> 'photos')",
        "for all using (bucket_id = 'films')",
        "for delete using (owner = auth.uid())",
        "for delete using (auth.uid() is not null)",
        "for delete using (false)",
    ] {
        let report = restrictive(narrows);
        let (id, why) = only_line(&report);
        assert_eq!(id, POLICY_ALLOWS_ALL, "{narrows}");
        assert!(why.contains("`p` on `storage.objects`"), "{why}");
        assert!(why.contains("as restrictive"), "{why}");
    }
    // One about another bucket, another command, other people, or that asks nothing, takes nothing away.
    for not in [
        "for delete to public using (bucket_id <> 'films')",
        "for update to public using (bucket_id <> 'photos')",
        "for delete to anon using (bucket_id <> 'photos')",
        "for delete to public using (true)",
    ] {
        assert_eq!(found(&restrictive(not)), [POLICY_ALLOWS_ALL], "{not}");
    }
    // The word in a policy's name is only a name.
    let named = after(&[
        "create policy \"as restrictive\" on storage.objects for delete using (bucket_id = 'photos');\n",
    ]);
    assert_eq!(found(&named), [POLICY_ALLOWS_ALL]);
    // The same on a table of the app's own.
    let table = "create table notes (id int, user_id uuid);\nalter table notes enable row level security;\n\
                 create policy \"p\" on notes for all using (true);\n";
    assert_eq!(found(&after(&[table])), [POLICY_ALLOWS_ALL]);
    let report = after(&[
        table,
        "create policy \"r\" on public.notes as restrictive using (auth.uid() = user_id);\n",
    ]);
    assert_eq!(only_line(&report).0, POLICY_ALLOWS_ALL);
}

#[test]
fn a_table_that_is_renamed_keeps_its_security_and_its_policies() {
    let notes = "create table notes (id int, user_id uuid);\nalter table notes enable row level security;\n\
                 create policy \"p\" on notes for all using (true);\n";
    let renamed = "alter table notes rename to entries;\n";
    let report = after(&[notes, renamed]);
    assert_eq!(found(&report), [POLICY_ALLOWS_ALL]);
    assert!(
        report.findings[0].title.contains("`p` on `entries`"),
        "{}",
        report.findings[0].title
    );
    // Put right under the new name.
    for put_right in [
        "drop policy \"p\" on entries;\n",
        "alter policy \"p\" on public.entries using (auth.uid() = user_id);\n",
        "drop table entries;\n",
    ] {
        let report = after(&[notes, renamed, put_right]);
        assert!(
            found(&report).is_empty(),
            "{put_right}: {:#?}",
            report.findings
        );
    }
    // What was unprotected stays so under its new name, and what is made anew under the old one is another table.
    let bare = after(&["create table a (id int);\nalter table a rename to b;\n"]);
    assert_eq!(found(&bare), [TABLE_WITHOUT_RLS]);
    assert!(
        bare.findings[0].title.contains("`b`"),
        "{}",
        bare.findings[0].title
    );
    let off = after(&[
        "create table a (id int);\nalter table a enable row level security;\n\
         alter table a disable row level security;\nalter table a rename to b;\n",
    ]);
    assert_eq!(found(&off), [TABLE_WITHOUT_RLS]);
    assert!(
        off.findings[0]
            .description
            .contains("line 3 switches row-level security off"),
        "{}",
        off.findings[0].description
    );
    let again = after(&[notes, renamed, "create table notes (id int);\n"]);
    let mut ids = found(&again);
    ids.sort_unstable();
    let mut both = [POLICY_ALLOWS_ALL, TABLE_WITHOUT_RLS];
    both.sort_unstable();
    assert_eq!(ids, both, "the new `notes` has nothing switched on");
    // A renamed column or constraint is no renamed table.
    for other in [
        "alter table notes rename column body to entries;\n",
        "alter table notes rename constraint a to entries;\n",
    ] {
        let report = after(&[notes, other]);
        assert!(report.findings[0].title.contains("on `notes`"), "{other}");
    }
}

#[test]
fn a_column_renamed_to_say_whose_row_it_is_says_so() {
    let made = "create table things (id int, held text);\nalter table things enable row level security;\n\
                create policy \"p\" on things for select using (true);\n";
    let _ = only_line(&after(&[made]));
    for renamed in [
        "alter table things rename column held to owner_id;\n",
        "alter table things rename \"held\" to \"owner_id\";\n",
    ] {
        assert_eq!(
            found(&after(&[made, renamed])),
            [POLICY_READS_ALL],
            "{renamed}"
        );
    }
}

#[test]
fn tables_written_as_schema_files_are_read_where_there_are_no_migrations() {
    let open = "create table notes (id int, user_id uuid);\nalter table notes enable row level security;\n\
                create policy \"p\" on notes for all using (true);\n";
    let right = "create table notes (id int, user_id uuid);\nalter table notes enable row level security;\n\
                 create policy \"p\" on notes for all using (auth.uid() = user_id);\n";
    for file in [
        "supabase/schemas/notes.sql",
        "apps/web/supabase/schemas/notes.sql",
    ] {
        let report = report_of(&[(file, open)]);
        assert_eq!(found(&report), [POLICY_ALLOWS_ALL], "{file}");
        assert_eq!(report.findings[0].location.file, file);
    }
    // The migrations are what runs, whatever the schema files say.
    let report = report_of(&[
        ("supabase/schemas/notes.sql", open),
        ("supabase/migrations/1_a.sql", right),
    ]);
    assert!(found(&report).is_empty(), "{:#?}", report.findings);
    let report = report_of(&[
        ("supabase/schemas/notes.sql", right),
        ("supabase/migrations/1_a.sql", open),
    ]);
    assert_eq!(found(&report), [POLICY_ALLOWS_ALL]);
    assert_eq!(
        report.findings[0].location.file,
        "supabase/migrations/1_a.sql"
    );
    // Another project's migrations are not this one's.
    let report = report_of(&[
        ("a/supabase/schemas/notes.sql", open),
        ("b/supabase/migrations/1_a.sql", right),
    ]);
    assert_eq!(found(&report), [POLICY_ALLOWS_ALL]);
}

#[test]
fn the_realtime_databases_test_mode_is_open_to_everybody() {
    let rules = |condition: &str| {
        let text =
            format!("{{ \"rules\": {{ \".read\": {condition}, \".write\": {condition} }} }}\n");
        report_of(&[("database.rules.json", text.as_str())])
    };
    assert_eq!(
        found(&rules("true")),
        found(&rules("\"now < 1767225600000\"")),
        "a date is read as `true` is"
    );
    let report = rules("\"now < 1767225600000\"");
    assert!(!report.findings.is_empty(), "test mode is found");
    for f in &report.findings {
        assert_eq!(f.rule_id, FIREBASE_OPEN);
        assert!(f.description.contains("only a date"), "{}", f.description);
    }
    for careful in [
        "\"now < 1767225600000 && auth.uid === 'a'\"",
        "\"data.child('until').val() > now\"",
        "\"newData.val() <= now\"",
        "false",
    ] {
        assert!(found(&rules(careful)).is_empty(), "{careful}");
    }
}
