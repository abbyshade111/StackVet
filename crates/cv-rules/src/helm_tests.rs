//! A chart's template, before Helm fills it in: what is read of it, and what is not (backlog 0905).

use crate::helm::{Filled, fill, marked};

fn filled(text: &str) -> Filled {
    let filled = fill(text).unwrap_or_else(|why| panic!("{why}:\n{text}"));
    assert_eq!(
        filled.text.matches('\n').count(),
        text.matches('\n').count(),
        "a line was gained or lost, so a finding would name the wrong one:\n{text}"
    );
    filled
}

fn gaps(filled: &Filled) -> Vec<(usize, usize)> {
    filled.gaps.iter().map(|g| (g.line, g.indent)).collect()
}

#[test]
fn an_action_in_a_line_is_marked_and_put_back() {
    let read =
        filled("image: {{ .Values.image }}:{{ .Values.tag }}\nname: \"{{ .Values.image }}\"\n");
    assert!(!read.text.contains("{{"), "{}", read.text);
    let marks: Vec<&str> = read.text.lines().collect();
    assert!(marked(marks[0]) && marked(marks[1]));
    assert_eq!(
        read.restore(&read.text),
        "image: {{ .Values.image }}:{{ .Values.tag }}\nname: \"{{ .Values.image }}\"\n"
    );
    // The same action is the same mark, so a volume and the mount that names it still meet; another is not.
    let first = marks[0].split(": ").nth(1).unwrap();
    let (image, tag) = first.split_once(':').unwrap();
    assert_eq!(marks[1], format!("name: \"{image}\""));
    assert_ne!(image, tag);
}

#[test]
fn an_action_alone_on_its_line_leaves_a_gap_where_it_writes() {
    let read = filled("a:\n  {{- toYaml .Values.a | nindent 8 }}\n  {{ include \"b\" . }}\nc: 1\n");
    assert_eq!(read.text, "a:\n  \n  \nc: 1\n");
    assert_eq!(gaps(&read), [(2, 8), (3, 2)]);
}

#[test]
fn a_comment_or_a_variable_writes_nothing() {
    let read = filled(
        "{{- /* a }} brace\nand a line */ -}}\n{{- $x := .Values.x -}}\n{{- $x = 1 }}\na: 1\n",
    );
    assert_eq!(read.text.trim(), "a: 1");
    assert!(read.gaps.is_empty());
}

#[test]
fn a_brace_in_quotes_ends_no_action() {
    for quoted in [
        r#"{{ default "}}" .x }}"#,
        "{{ default `}}` .x }}",
        r#"{{ default "\"}}" .x }}"#,
    ] {
        let read = filled(&format!("a: {quoted}\nb: 1\n"));
        assert_eq!(read.restore(&read.text), format!("a: {quoted}\nb: 1\n"));
        assert_eq!(read.text.matches('}').count(), 0, "{quoted}");
    }
}

/// What stands in a condition is written only when a value says so; both branches of one are.
#[test]
fn what_stands_in_a_condition_is_taken_out() {
    let read = filled(
        "kind: Pod\nspec:\n  {{- if .Values.a }}\n  hostNetwork: true\n  {{- else }}\n  hostPID: true\n  {{- end }}\n  \
         hostIPC: true\n",
    );
    assert!(!read.text.contains("hostNetwork") && !read.text.contains("hostPID"));
    assert!(read.text.contains("hostIPC: true"), "{}", read.text);
    assert_eq!(gaps(&read), [(3, 2), (4, 2), (5, 2), (6, 2), (7, 2)]);
}

/// A condition around the whole object is about whether it is there at all, and one object's says nothing of the next.
#[test]
fn a_condition_around_the_whole_object_is_read_through() {
    let read = filled(
        "{{- if .Values.on -}}\napiVersion: v1\nkind: Pod\nspec:\n  {{- if .Values.a }}\n  hostPID: true\n  {{- end }}\n  \
         hostNetwork: true\n{{- end }}\n---\n{{- range .Values.jobs }}\nkind: Pod\nspec:\n  hostIPC: true\n{{- end }}\n",
    );
    assert!(read.text.contains("hostNetwork: true") && read.text.contains("hostIPC: true"));
    assert!(!read.text.contains("hostPID"), "{}", read.text);
    // The other branch of such a condition is another object, written in place of the first.
    let other =
        filled("{{ if .a }}\nkind: Pod\nx: 1\n{{ else }}\nkind: Job\ny: 1\n{{ end }}\nz: 1\n");
    assert!(other.text.contains("x: 1") && other.text.contains("z: 1"));
    assert!(!other.text.contains("y: 1"), "{}", other.text);
}

#[test]
fn a_helper_s_text_is_no_object() {
    let read = filled(
        "{{- define \"a\" }}\nkind: Pod\n{{- if .x }}\nb: 1\n{{- end }}\n{{- end }}\nc: 1\n",
    );
    assert_eq!(read.text.trim(), "c: 1");
}

#[test]
fn a_condition_within_a_line_is_one_value() {
    let read = filled("kind: Pod\nreplicas: {{ if .a }}1{{ else }}{{ .b }}{{ end }}\n");
    assert_eq!(
        read.restore(&read.text),
        "kind: Pod\nreplicas: {{ if .a }}1{{ else }}{{ .b }}{{ end }}\n"
    );
    assert!(marked(read.text.lines().nth(1).unwrap()));
    assert!(!read.text.contains('1') || !read.text.contains("}}"));
}

#[test]
fn a_template_that_does_not_hold_together_is_refused() {
    for (text, why) in [
        ("a: {{ .x\n", "nothing closes"),
        ("a: 1\n{{ end }}\n", "closes nothing"),
        ("{{ else }}\n", "outside a condition"),
        ("{{ if .x }}\na: 1\n", "nothing ends"),
        ("{{ /* a\n", "nothing closes"),
        ("{{ \"a\n", "nothing closes"),
        ("a: \u{E000}0\u{E001}{{ .x }}\n", "private use"),
    ] {
        let said = fill(text).expect_err(text);
        assert!(said.contains(why), "{text}: {said}");
    }
}

/// Letters of more than one byte, beside braces and in them, are neither split nor counted wrong.
#[test]
fn letters_of_more_than_one_byte_are_read() {
    let read = filled("a: é{{ \"é}}\" }}é\nb: {{/* é */}}ü\n");
    assert_eq!(read.restore(&read.text), "a: é{{ \"é}}\" }}é\nb: ü\n");
}

/// A line of nothing but actions is read in one go, and so is one of nothing but openings.
#[test]
fn a_very_long_template_is_read_in_a_moment() {
    let started = std::time::Instant::now();
    for unit in [
        "{{ .a }}",
        "{{ if .a }}{{ end }}",
        "{{ .a }}\n",
        "{{",
        "{{ \"",
    ] {
        let _ = fill(&format!("kind: Pod\n{}", unit.repeat(40_000)));
    }
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
}

fn may_confine(container: &str) -> bool {
    let text = format!(
        "kind: Pod\nspec:\n  containers:\n{container}\n  volumes: []\n  {{{{ .after }}}}\n"
    );
    filled(&text).may_confine(4)
}

#[test]
fn helm_can_confine_a_container_only_where_it_can_write_such_a_setting() {
    for (container, may) in [
        ("    - name: app\n      image: {{ .Values.image }}", false),
        (
            "    - name: app\n      resources:\n        {{- toYaml .Values.r | nindent 8 }}",
            false,
        ),
        (
            "    - name: app\n      securityContext:\n        {{- toYaml .Values.s | nindent 8 }}",
            true,
        ),
        (
            "    - name: app\n      {{- include \"more\" . | nindent 6 }}",
            true,
        ),
        (
            "    - name: app\n      {{- with .Values.s }}\n      securityContext: 1\n      {{- end }}",
            true,
        ),
        (
            "    - name: app\n      securityContext: {{ toYaml .Values.s | nindent 8 }}",
            true,
        ),
        (
            "    - name: app\n      image: a\n  {{- with .Values.v }}\n  nodeName: b\n  {{- end }}",
            false,
        ),
        ("    -\n      name: app", true),
    ] {
        assert_eq!(may_confine(container), may, "{container}");
    }
}
