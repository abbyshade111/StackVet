//! What a file's words say of the models it uses, one whole file at a time.

use super::*;

/// Each use in short words: `gpt-4o@3`, `down:org/name#commit@1`, or `?@4`.
fn read(source: &str) -> Vec<String> {
    (in_text(language_of(source), source).into_iter())
        .map(|u| {
            let said = match u.said {
                Said::Named(How::AskedFor, name, _) => name,
                Said::Named(How::Downloaded, name, None) => format!("down:{name}"),
                Said::Named(How::Downloaded, name, Some(c)) => format!("down:{name}#{}", &c[..4]),
                Said::NotNamed => "?".to_owned(),
            };
            format!("{said}@{}", u.line)
        })
        .collect()
}

/// These files are Python or JavaScript, and only one of them has `import x` with no quotes after it.
fn language_of(source: &str) -> &'static str {
    if source.contains("';") || source.contains("({") {
        "javascript"
    } else {
        "python"
    }
}

#[test]
fn a_hosted_model_is_named_as_the_code_names_it() {
    for (source, is) in [
        (
            "import OpenAI from 'openai';\nconst r = await client.chat.completions.create({\n  model: 'gpt-4o-2024-08-06',\n  messages,\n});\n",
            "gpt-4o-2024-08-06@3",
        ),
        (
            "from anthropic import Anthropic\nr = client.messages.create(model=\"claude-opus-4-1\", max_tokens=9)\n",
            "claude-opus-4-1@2",
        ),
        // A name `sv` has never heard of, given to a service.
        (
            "from openai import OpenAI\nr = c.create(model=\"in-house-7\")\n",
            "in-house-7@2",
        ),
        (
            "import { openai } from '@ai-sdk/openai';\nconst m = openai('gpt-4o-mini');\n",
            "gpt-4o-mini@2",
        ),
        (
            "import anthropic\nMODEL = \"claude-sonnet-4-5\"\n",
            "claude-sonnet-4-5@2",
        ),
        (
            "client.invoke_model(modelId='us.anthropic.claude-3-5-sonnet-20241022-v2:0')\n",
            "us.anthropic.claude-3-5-sonnet-20241022-v2:0@1",
        ),
        (
            "e = embed('text-embedding-3-small')\n",
            "text-embedding-3-small@1",
        ),
    ] {
        assert_eq!(read(source), [is], "{source}");
    }
}

#[test]
fn a_model_chosen_by_a_setting_or_a_variable_is_a_place_not_named() {
    for (source, is) in [
        (
            "import openai\nr = c.create(model=os.environ['MODEL'])\n",
            vec!["?@2"],
        ),
        (
            "import OpenAI from 'openai';\nc.create({ model: process.env.MODEL, messages });\n",
            vec!["?@2"],
        ),
        (
            "import OpenAI from 'openai';\nc.create({ model, messages });\n",
            vec!["?@2"],
        ),
        // The setting may choose another than the one the code falls back to.
        (
            "import OpenAI from 'openai';\nconst m = process.env.MODEL || 'gpt-4o';\nc.create({ model: m });\n",
            vec!["?@3", "gpt-4o@2"],
        ),
        // Set twice, so which one is used is not said.
        (
            "import openai\nm = \"in-house-1\"\nm = \"in-house-2\"\nc.create(model=m)\n",
            vec!["?@4"],
        ),
    ] {
        let mut found = read(source);
        found.sort();
        assert_eq!(found, is, "{source}");
    }
}

#[test]
fn a_name_the_file_sets_once_is_followed() {
    let source = "import openai\nWHICH = \"in-house-7\"\nr = c.create(model=WHICH)\n";
    assert_eq!(read(source), ["in-house-7@3"]);
}

#[test]
fn a_download_says_whether_it_is_pinned() {
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let hub = "from transformers import AutoModel, pipeline\n";
    for (call, is) in [
        (
            "AutoModel.from_pretrained(\"org/name\")".to_owned(),
            "down:org/name@2",
        ),
        (
            format!("AutoModel.from_pretrained(\n  \"org/name\",\n  revision=\"{commit}\")"),
            "down:org/name#0123@2",
        ),
        // A branch's name is not a pin.
        (
            "AutoModel.from_pretrained(\"org/name\", revision=\"main\")".to_owned(),
            "down:org/name@2",
        ),
        (
            "pipeline(\"text-generation\", model=\"org/name\")".to_owned(),
            "down:org/name@2",
        ),
        (
            "pipeline(\"text-generation\", \"org/name\")".to_owned(),
            "down:org/name@2",
        ),
        // The library picks a model of its own.
        ("pipeline(\"sentiment-analysis\")".to_owned(), "?@2"),
        (
            "AutoModel.from_pretrained(settings.model)".to_owned(),
            "?@2",
        ),
        (
            "AutoModel.from_pretrained(\"./models/ours\")".to_owned(),
            "?@2",
        ),
    ] {
        assert_eq!(read(&format!("{hub}x = {call}\n")), [is], "{call}");
    }
}

/// Each of these holds a word that looks like a model, or a setting's, and uses none.
#[test]
fn words_that_only_look_like_a_model_are_not_listed() {
    for source in [
        "x = \"command\"\ny = 'mistral'\nz = \"gemini\"\n",
        "# import openai\n# c.create(model=\"gpt-4o\")\n",
        "class Car(Base):\n    model = \"Model S\"\n    make = models.CharField()\n",
        "import openai\nclass Car:\n    model: str\n    model: Optional[str] = None\n",
        "import { pipeline } from 'node:stream/promises';\nawait pipeline(a, b);\n",
        "import OpenAI from 'openai';\nimport { model, other } from './db';\n",
        "import openai\nc.create(model=\"a sentence, not a name\")\n",
        "import openai\nmodel = OpenAI(key)\n",
        // `model` given to something that is no AI service, in a file that names none.
        "from cars import shop\nshop.order(model=\"corolla-2024\", color=\"red\")\nshop.order(model=chosen)\n",
    ] {
        assert!(read(source).is_empty(), "{source}: {:?}", read(source));
    }
}

#[test]
fn nothing_else_a_call_was_given_is_kept() {
    let secret = ["sk", "-", "x9".repeat(20).as_str()].concat();
    let source = format!(
        "import openai\nc.create(api_key=\"{secret}\", model=load(\"{secret}\"), prompt=\"private words\")\n"
    );
    let said = format!("{:?}", in_text("python", &source));
    assert!(
        !said.contains(&secret) && !said.contains("private"),
        "{said}"
    );
}

/// Found by running it on this repository, which calls no model, and says a good deal about them.
#[test]
fn a_sentence_a_type_and_an_argument_are_not_uses() {
    for (language, source) in [
        (
            "rust",
            "// openai\nlet a = \"openai: kept from the model: the message did\";\n",
        ),
        (
            "rust",
            "use openai;\nlet a = \"\\\n   back to the model: if the AI feature \\\n\";\n",
        ),
        (
            "rust",
            "use openai;\npub struct A {\n    pub model: Vec<Entry>,\n}\n",
        ),
        (
            "rust",
            "let fix = \"Name a dated version (`gpt-4o-2024-08-06`)\";\n",
        ),
        (
            "javascript",
            "import OpenAI from 'openai';\nlog(api, model, input);\n",
        ),
        (
            "javascript",
            "import OpenAI from 'openai';\nfunction ask({ model, input }) {\n}\n",
        ),
        (
            "javascript",
            "import OpenAI from 'openai';\nconst ask = ({ input, model }) => input;\n",
        ),
        (
            "javascript",
            "import OpenAI from 'openai';\nconst { input, model } = body;\n",
        ),
        ("javascript", "import OpenAI, { model } from 'openai';\n"),
    ] {
        let found = in_text(language, source);
        assert!(found.is_empty(), "{source}: {found:?}");
    }
    // The same words where they are a use.
    for (source, line) in [
        (
            "import OpenAI from 'openai';\nc.create({\n  messages,\n  model,\n  user,\n});\n",
            4,
        ),
        (
            "import OpenAI from 'openai';\nconst r = await c.create({ messages, model });\n",
            2,
        ),
        (
            "import OpenAI from 'openai';\nc.create({ model: chosen, messages });\n",
            2,
        ),
    ] {
        let found = in_text("javascript", source);
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        assert_eq!((found[0].line, &found[0].said), (line, &Said::NotNamed));
    }
    assert_eq!(in_text("javascript", "ask(`gpt-4o`);\n").len(), 1);
}
