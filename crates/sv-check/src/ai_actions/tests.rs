//! Tools an app gives its model, and which of them act with nobody asked.

use super::*;
use sv_frameworks::scratch::Scratch;

mod calls;

fn checked(files: &[(&str, &str)]) -> ConfigReport {
    let dir = Scratch::new("ai-actions");
    for (name, text) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let listing = Listing::of(dir.path());
    assert_eq!(
        listing.app_files().count(),
        files.len(),
        "the setup: every file is read"
    );
    let mut report = ConfigReport::default();
    check(&listing, &mut report);
    assert!(report.passed.is_empty(), "this check credits nothing");
    report
}

/// Each finding as its tool and what the tool does: `delete_user deletes something`.
fn found(files: &[(&str, &str)]) -> Vec<String> {
    let report = checked(files);
    assert!(report.not_assessed.is_empty(), "{:?}", report.not_assessed);
    report
        .findings
        .iter()
        .map(|f| {
            assert_eq!(f.requirement_ids, ["C9.2.1"]);
            let tool = f.title.rsplit('`').nth(1).unwrap();
            let does = f.description.split(", which ").nth(1).unwrap();
            format!("{tool} {}", does.split(" (`").next().unwrap())
        })
        .collect()
}

fn python(text: &str) -> Vec<String> {
    found(&[("app.py", text)])
}

fn typescript(text: &str) -> Vec<String> {
    found(&[("app.ts", text)])
}

const DELETES: [&str; 1] = ["delete_user deletes something"];
const DELETES_JS: [&str; 1] = ["deleteUser deletes something"];

/// A LangChain tool that deletes, with `before` written ahead of the deleting.
fn deletes_after(before: &str) -> String {
    format!(
        "from langchain_core.tools import tool\n\n@tool\ndef delete_user(user_id: str):\n    \
         \"\"\"Delete a user.\"\"\"\n    {before}\n    session.delete(user_id)\n    return 'done'\n"
    )
}

#[test]
fn every_way_python_gives_a_model_a_function_is_read() {
    let body = "    User.objects.filter(id=user_id).delete()\n";
    for text in [
        format!("@tool\ndef delete_user(user_id):\n{body}"),
        format!("@tool('remove', return_direct=True)\nasync def delete_user(user_id):\n{body}"),
        format!("@function_tool\ndef delete_user(user_id):\n{body}"),
        format!("helper = Agent('openai:gpt-5')\n@helper.tool\ndef delete_user(user_id):\n{body}"),
        format!("@support_agent.tool_plain\ndef delete_user(user_id):\n{body}"),
        format!("def delete_user(user_id):\n{body}\nagent = Agent(tools=[delete_user])\n"),
        format!("def delete_user(user_id):\n{body}\nllm = llm.bind_tools([delete_user])\n"),
        format!("def delete_user(user_id):\n{body}\nmy_tools = [delete_user]\n"),
        format!("def delete_user(user_id):\n{body}\nt = Tool(func=delete_user)\n"),
        format!(
            "def delete_user(user_id):\n{body}\nt = StructuredTool.from_function(delete_user)\n"
        ),
        format!(
            "def delete_user(user_id):\n{body}\nmy_tool = {{'type': 'function', 'function': {{'name': 'delete_user', \
             'parameters': {{}}}}}}\n"
        ),
        format!(
            "def delete_user(user_id):\n{body}\nmy_tool = {{'name': 'delete_user', 'input_schema': {{}}}}\n"
        ),
    ] {
        assert_eq!(
            python(&text)
                .iter()
                .map(|f| f.split_once(' ').unwrap().1)
                .collect::<Vec<_>>(),
            ["deletes something"],
            "{text}"
        );
    }
    let class = "class DeleteUser(BaseTool):\n    name: str = 'delete_user'\n    def _run(self, user_id):\n        \
                 session.delete(user_id)\n";
    assert_eq!(python(class), ["DeleteUser deletes something"]);
}

#[test]
fn every_way_javascript_gives_a_model_a_function_is_read() {
    let body = "{ await prisma.user.delete({ where: { id } }); }";
    for text in [
        format!(
            "export const deleteUser = tool({{ parameters: z.object({{}}), execute: async ({{ id }}) => {body} }});"
        ),
        format!("export const deleteUser = tool({{ async execute({{ id }}) {body} }});"),
        format!("const deleteUser = tool(async ({{ id }}) => {body}, {{ schema }});"),
        format!(
            "const deleteUser = new DynamicStructuredTool({{ func: async ({{ id }}) => {body} }});"
        ),
        format!(
            "async function deleteUser(id) {body}\nconst tools = [{{ name: 'delete_user', input_schema: {{}} }}];"
        ),
        format!(
            "const run = {{ deleteUser: async (id) => {body} }};\nconst aTool = {{ name: 'deleteUser', parameters: {{}} }};"
        ),
        format!(
            "async function deleteUser(id) {body}\nconst agent = new Agent({{ tools: [deleteUser] }});"
        ),
    ] {
        let found = typescript(&text);
        assert_eq!(found.len(), 1, "{text}: {found:?}");
        assert!(found[0].ends_with("deletes something"), "{text}: {found:?}");
    }
    let class = "class DeleteUser extends StructuredTool { name = 'x'; async _call({ id }) { \
                 await prisma.user.delete({ where: { id } }); } }";
    assert_eq!(typescript(class), ["DeleteUser deletes something"]);
}

#[test]
fn what_is_not_the_apps_own_tool_is_not_read() {
    for text in [
        // For somebody else's agent, which is what has to ask.
        "mcp = FastMCP('x')\n@mcp.tool()\ndef delete_user(user_id):\n    session.delete(user_id)\n",
        "def delete_user(user_id):\n    session.delete(user_id)\nmy_tool = {'name': 'delete_user', 'inputSchema': {}}\n",
        // No model is given it.
        "tool = 1\ndef delete_user(user_id):\n    session.delete(user_id)\n",
        // Described, with no function of the name.
        "my_tool = {'name': 'delete_user', 'parameters': {}}\ndef other(user_id):\n    session.delete(user_id)\n",
    ] {
        assert_eq!(python(text), [""; 0], "{text}");
    }
    let server = "server.tool('deleteUser', {}, async ({ id }) => { await prisma.user.delete({ where: { id } }); });";
    assert_eq!(typescript(server), [""; 0]);
}

#[test]
fn each_kind_of_serious_action_in_python() {
    for (action, does) in [
        ("smtplib.SMTP('x').sendmail(a, b, c)", "sends a message"),
        ("import smtplib; s.send_message(m)", "sends a message"),
        ("ses.send_email(Source=a)", "sends a message"),
        ("client.chat_postMessage(text=x)", "sends a message"),
        (
            "from twilio.rest import Client; client.messages.create(body=x)",
            "sends a message",
        ),
        ("stripe.Refund.create(charge=x)", "moves money"),
        ("stripe.PaymentIntent.create(amount=x)", "moves money"),
        (
            "cur.execute('DELETE FROM users WHERE id = %s', (x,))",
            "deletes something",
        ),
        (
            "cur.execute(f\"\"\"\n  delete from {table}\"\"\")",
            "deletes something",
        ),
        (
            "q = 'DROP TABLE users'; cur.execute(q)",
            "deletes something",
        ),
        ("db.users.delete_many({})", "deletes something"),
        ("os.remove(x)", "deletes something"),
        ("shutil.rmtree(x)", "deletes something"),
        ("Path(x).unlink()", "deletes something"),
        (
            "subprocess.run(x, shell=True)",
            "runs a command decided while it runs",
        ),
        ("os.system(x)", "runs a command decided while it runs"),
        (
            "subprocess.run([x, '-v'])",
            "runs a command decided while it runs",
        ),
        ("exec(x)", "runs a command decided while it runs"),
    ] {
        let text = format!("@tool\ndef act(x):\n    {action}\n");
        assert_eq!(python(&text), [format!("act {does}")], "{action}");
    }
}

#[test]
fn each_kind_of_serious_action_in_javascript() {
    for (top, action, does) in [
        (
            "import nodemailer from 'nodemailer'",
            "await transport.sendMail(x)",
            "sends a message",
        ),
        (
            "import { Resend } from 'resend'",
            "await resend.emails.send(x)",
            "sends a message",
        ),
        ("", "await slack.chat.postMessage(x)", "sends a message"),
        (
            "",
            "await stripe.refunds.create({ charge: x })",
            "moves money",
        ),
        ("", "await stripe.paymentIntents.confirm(x)", "moves money"),
        (
            "",
            "await supabase.from('users').delete().eq('id', x)",
            "deletes something",
        ),
        ("", "await User.findByIdAndDelete(x)", "deletes something"),
        (
            "",
            "db.prepare('DELETE FROM users WHERE id = ?').run(x)",
            "deletes something",
        ),
        (
            "",
            "await sql`DELETE FROM users WHERE id = ${x}`",
            "deletes something",
        ),
        ("", "await fs.promises.rm(x)", "deletes something"),
        (
            "import { exec } from 'child_process'",
            "exec(x)",
            "runs a command decided while it runs",
        ),
    ] {
        let text = format!("{top}\nconst act = tool({{ execute: async (x) => {{ {action}; }} }});");
        assert_eq!(typescript(&text), [format!("act {does}")], "{action}");
    }
}

const NONE: [&str; 0] = [];

#[test]
fn a_method_given_as_a_tool_is_read() {
    let given = |how: &str| {
        format!(
            "class Desk:\n    def delete_user(self, x):\n        session.delete(x)\n    def start(self):\n        {how}\n"
        )
    };
    for how in [
        "Agent(tools=[self.delete_user])",
        "tools = [FunctionTool(self.delete_user)]",
    ] {
        assert_eq!(python(&given(how)), DELETES, "{how}");
    }
    // A method of something else is not known to be this one.
    assert_eq!(python(&given("Agent(tools=[other.delete_user])")), NONE);
}

#[test]
fn a_tool_that_asks_a_person_first_is_not_reported() {
    assert_eq!(python(&deletes_after("pass")), DELETES, "the setup");
    for asking in [
        "answer = interrupt({'delete': user_id})",
        "if input('Delete? ') != 'y': return",
        "if not request_approval(user_id): return",
        "if not Confirm.ask('Delete?'): return",
        "await ctx.request_confirmation(hint='Delete?')",
        "raise ApprovalRequired()",
        "if get_user_input('Delete?') != 'y': return",
        "ask_human('Delete?')",
    ] {
        assert_eq!(python(&deletes_after(asking)), NONE, "{asking}");
    }
    let own = "\ndef request_approval(user_id):\n    return queue.wait(user_id)\n";
    let text = deletes_after("if not request_approval(user_id): return") + own;
    assert_eq!(python(&text), NONE, "{text}");
    let js = "const deleteUser = tool({ execute: async ({ id }) => { if (!(await requestApproval(id))) return; \
              await prisma.user.delete({ where: { id } }); } });";
    assert_eq!(typescript(js), NONE);
}

#[test]
fn a_librarys_own_setting_asks_a_person_unless_it_is_off() {
    let tool = |setting: &str| {
        format!(
            "@function_tool({setting})\ndef delete_user(user_id):\n    session.delete(user_id)\n"
        )
    };
    for on in [
        "needs_approval=True",
        "requires_confirmation=True",
        "require_confirmation=is_big",
        "needs_approval=lambda ctx, args: args.big",
    ] {
        assert_eq!(python(&tool(on)), NONE, "{on}");
    }
    for off in [
        "",
        "needs_approval=False",
        "needs_approval=None",
        "needs_approval=lambda ctx, args: False",
        "description_override='needs_approval=True'",
    ] {
        assert_eq!(python(&tool(off)), DELETES, "{off}");
    }
    let js = |setting: &str| {
        format!(
            "const deleteUser = tool({{ {setting} execute: async ({{ id }}) => {{ \
             await prisma.user.delete({{ where: {{ id }} }}); }} }});"
        )
    };
    assert_eq!(typescript(&js("needsApproval: true,")), NONE);
    for off in [
        "",
        "needsApproval: false,",
        "needsApproval: async () => false,",
        "// needsApproval: true\n",
    ] {
        assert_eq!(typescript(&js(off)), DELETES_JS, "{off}");
    }
    let class = |on: &str| {
        format!(
            "class Remove(BaseTool):\n    requires_confirmation = {on}\n    def _run(self, x):\n        \
             session.delete(x)\n"
        )
    };
    assert_eq!(python(&class("True")), NONE);
    assert_eq!(python(&class("False")), ["Remove deletes something"]);
    // A function made a tool in two ways, one of which asks.
    let twice = "def delete_user(x):\n    session.delete(x)\n\
                 t = FunctionTool(delete_user, require_confirmation=True)\nagent = Agent(tools=[delete_user])\n";
    assert_eq!(python(twice), NONE);
}

/// Each written to look as if a person is asked, when nobody is.
#[test]
fn what_only_looks_like_asking_does_not_count() {
    for fake in [
        "# request_approval(user_id)",
        "log.info('approval: request_approval(user_id)')",
        "send_confirmation_email(user_id)",
        "log_approval(user_id)",
        "approve(user_id)",
        "user = get_user(user_id)",
    ] {
        let fake = format!("{fake}\n    pass");
        assert_eq!(python(&deletes_after(&fake)), DELETES, "{fake}");
    }
    // One of the app's own that asks nobody.
    let text = deletes_after("if not get_approval(user_id): return")
        + "\ndef get_approval(user_id):\n    return True\n";
    assert_eq!(python(&text), DELETES);
    // Asked when it is already done.
    let after = "@tool\ndef delete_user(user_id):\n    session.delete(user_id)\n    request_approval(user_id)\n";
    assert_eq!(python(after), DELETES);
    // Imported and never used, and a pause that names nothing or is off.
    for unused in [
        "from langchain.agents.middleware import HumanInTheLoopMiddleware\n",
        "graph = builder.compile(interrupt_before=[])\n",
        "task = Task(human_input=False)\n",
        "agent = Assistant(human_input_mode='NEVER')\n",
    ] {
        let text = unused.to_owned() + &deletes_after("pass");
        assert_eq!(python(&text), DELETES, "{unused}");
    }
}

#[test]
fn an_argument_the_model_fills_in_is_no_persons_yes_and_the_finding_says_so() {
    let text = "@tool\ndef delete_user(user_id: str, confirmed: bool = False):\n    if not confirmed:\n        \
                return 'Ask the user first'\n    session.delete(user_id)\n";
    let report = checked(&[("app.py", text)]);
    let [finding] = report.findings.as_slice() else {
        panic!("{:?}", report.findings);
    };
    let said = &finding.description;
    assert!(
        said.contains("Its `confirmed` argument is not a person's yes"),
        "{said}"
    );
    assert!(said.contains("(`session.delete`, at app.py:5)"), "{said}");
    assert_eq!(finding.location.file, "app.py");
    assert_eq!(finding.location.line, 2);
    let plain = checked(&[("app.py", &deletes_after("pass"))]);
    assert!(!plain.findings[0].description.contains("argument is not"));
}

#[test]
fn an_app_that_pauses_for_a_person_elsewhere_is_said_to_be_not_assessed() {
    for (pause, at) in [
        (
            "graph = builder.compile(interrupt_before=['tools'])\n",
            "run.py:1",
        ),
        (
            "agent = create_agent(middleware=[HumanInTheLoopMiddleware(interrupt_on=x)])\n",
            "run.py:1",
        ),
        (
            "ctx.write_event_to_stream(InputRequiredEvent(prefix='Sure?'))\n",
            "run.py:1",
        ),
        ("task = Task(human_input=True)\n", "run.py:1"),
        ("agent = Assistant(human_input_mode='ALWAYS')\n", "run.py:1"),
        (
            "def run(answer):\n    for call in answer.tool_calls:\n        if input('Run it? ') == 'y':\n            \
             go(call)\n",
            "run.py:3",
        ),
        (
            "def run(answer):\n    for call in answer.tool_calls:\n        go(call)\n\ndef go(call):\n    \
             request_approval(call)\n",
            "run.py:6",
        ),
    ] {
        let report = checked(&[("app.py", &deletes_after("pass")), ("run.py", pause)]);
        assert!(report.findings.is_empty(), "{pause}: {:?}", report.findings);
        let [(id, why)] = report.not_assessed.as_slice() else {
            panic!("{pause}: {:?}", report.not_assessed);
        };
        assert_eq!(id, ACTS_UNASKED);
        assert!(
            why.contains(at) && why.contains("`delete_user` (app.py:4)"),
            "{why}"
        );
    }
    let js = "const deleteUser = tool({ execute: async ({ id }) => { await prisma.user.delete({ where: { id } }); } });";
    let events = "export const ask = () => cliHumanInputEvent.with({ type: 'cli_human_input' });";
    let report = checked(&[("app.ts", js), ("run.ts", events)]);
    assert!(report.findings.is_empty());
    assert_eq!(report.not_assessed.len(), 1);
    // An app that pauses, with nothing serious to pause for, is not mentioned.
    let quiet = checked(&[(
        "run.py",
        "graph = builder.compile(interrupt_before=['tools'])\n",
    )]);
    assert!(quiet.not_assessed.is_empty());
}

#[test]
fn asking_in_another_part_of_the_app_says_nothing_about_its_tools() {
    for elsewhere in [
        "def close_account(user):\n    if input('Sure? ') == 'y':\n        leave(user)\n",
        "@tool\ndef refund(x):\n    '''From tool_calls.'''\n    request_approval(x)\n    stripe.Refund.create(charge=x)\n",
    ] {
        let files = [("app.py", &*deletes_after("pass")), ("other.py", elsewhere)];
        assert_eq!(found(&files), DELETES, "{elsewhere}");
    }
}

#[test]
fn the_tools_not_assessed_are_named_up_to_four_and_the_rest_counted() {
    let tools: String = (1..=6)
        .map(|n| format!("@tool\ndef remove_{n}(x):\n    session.delete(x)\n"))
        .collect();
    let pause = "graph = builder.compile(interrupt_before=['tools'])\n";
    let report = checked(&[("app.py", &tools), ("run.py", pause)]);
    let why = &report.not_assessed[0].1;
    assert!(why.contains("`remove_4` (app.py:11), and 2 more."), "{why}");
    assert!(!why.contains("remove_5"), "{why}");
}

#[test]
fn the_apps_own_functions_are_followed_two_calls_down() {
    let tool = "from accounts import remove\n@tool\ndef delete_user(x):\n    remove(x)\n";
    let accounts = "from store import wipe\ndef remove(x):\n    wipe(x)\n";
    let store = "def wipe(x):\n    session.delete(x)\n";
    let files = [
        ("app.py", tool),
        ("accounts.py", accounts),
        ("store.py", store),
    ];
    assert_eq!(found(&files), DELETES);
    let said = &checked(&files).findings[0].description;
    assert!(said.contains("at store.py:2"), "{said}");
    // Asked on the way down.
    let asks = "from store import wipe\ndef remove(x):\n    request_approval(x)\n    wipe(x)\n";
    let files = [("app.py", tool), ("accounts.py", asks), ("store.py", store)];
    assert_eq!(found(&files), NONE);
    // By the module's name.
    let by_module = "import accounts\n@tool\ndef delete_user(x):\n    accounts.remove(x)\n";
    let files = [
        ("app.py", by_module),
        ("accounts.py", accounts),
        ("store.py", store),
    ];
    assert_eq!(found(&files), DELETES);
    // Three calls down is too far.
    let further = "from disk import scrub\ndef wipe(x):\n    scrub(x)\n";
    let disk = "def scrub(x):\n    session.delete(x)\n";
    let files = [
        ("app.py", tool),
        ("accounts.py", accounts),
        ("store.py", further),
        ("disk.py", disk),
    ];
    assert_eq!(found(&files), NONE);
    let js = "import { remove } from './accounts';\nconst deleteUser = tool({ execute: async ({ id }) => remove(id) });";
    let accounts =
        "export async function remove(id) { await prisma.user.delete({ where: { id } }); }";
    let files = [("app.ts", js), ("accounts.ts", accounts)];
    assert_eq!(found(&files), DELETES_JS);
}

#[test]
fn a_function_is_followed_only_when_the_text_says_which_it_is() {
    let tool = "from accounts import remove\n@tool\ndef delete_user(x):\n    remove(x)\n";
    let accounts = "def remove(x):\n    session.delete(x)\n";
    assert_eq!(
        found(&[("app.py", tool), ("accounts.py", accounts)]),
        DELETES,
        "the setup"
    );
    let another = "def remove(x):\n    pass\n";
    let files = [
        ("app.py", tool),
        ("accounts.py", accounts),
        ("old.py", another),
    ];
    assert_eq!(found(&files), NONE, "two of one name");
    let not_imported = "@tool\ndef delete_user(x):\n    remove(x)\n";
    let files = [("app.py", not_imported), ("accounts.py", accounts)];
    assert_eq!(found(&files), NONE, "never imported");
    let round = "@tool\ndef a(x):\n    b(x)\ndef b(x):\n    a(x)\n";
    assert_eq!(python(round), NONE, "two that call each other end");
    // A table says which function a name runs.
    let table = "def remove(x):\n    session.delete(x)\nTOOLS = [{'name': 'delete_user', 'parameters': {}}]\n\
                 RUN = {'delete_user': remove}\n";
    assert_eq!(python(table), DELETES);
}

/// What an app does for itself, and not because the model asked for it.
#[test]
fn an_apps_own_housekeeping_is_not_the_models_doing() {
    for quiet in [
        "os.remove(CACHE)",
        "os.remove(tmp_path)",
        "subprocess.run(['git', 'log', x])",
        "subprocess.run(f'git log {x}', shell=True)",
        "cmd = ['git', 'log', x]\n    subprocess.run(cmd)",
        "cmd = [BROWSER, x]\n    subprocess.run(cmd)",
        "cur.execute('SELECT * FROM deleted WHERE id = %s', (x,))",
        "note = 'DELETE FROM users'",
        "print('DELETE FROM users')",
        "cache.delete(x)",
        "requests.delete(x)",
        "chat.send_message(x)",
        "anthropic.messages.create(x)",
    ] {
        let text = format!("@tool\ndef act(x):\n    {quiet}\n");
        assert_eq!(python(&text), NONE, "{quiet}");
    }
    // Reached from a tool, with nothing the model chose handed on.
    let sweep = |given: &str| {
        format!(
            "@tool\ndef act(x):\n    sweep({given})\ndef sweep(which):\n    session.delete(which)\n"
        )
    };
    assert_eq!(python(&sweep("OLD")), NONE);
    assert_eq!(python(&sweep("x")), ["act deletes something"]);
    // A file the model named, deleted one call down, and two.
    let deep = |call: &str| {
        format!(
            "@tool\ndef act(x):\n    one(x)\ndef one(x):\n    {call}(x)\ndef two(x):\n    os.remove(x)\n"
        )
    };
    assert_eq!(python(&deep("os.remove")), ["act deletes something"]);
    assert_eq!(python(&deep("two")), NONE);
    for quiet in [
        "seen.delete(x)",
        "pattern.exec(x)",
        "window.postMessage(x)",
        "list.forEach((i) => i.destroy())",
    ] {
        let text = format!(
            "// child_process\nconst act = tool({{ execute: async (x) => {{ {quiet}; }} }});"
        );
        assert_eq!(typescript(&text), NONE, "{quiet}");
    }
}

#[test]
fn only_the_argument_the_model_chose_is_theirs() {
    let tool = |call: &str| {
        format!(
            "@tool\ndef act(x: str, ctx=None):\n    {call}\ndef go(program, words=OLD, *rest):\n    \
             subprocess.run([program, words])\n"
        )
    };
    let runs = ["act runs a command decided while it runs"];
    for theirs in [
        "go(x)",
        "go(words='a', program=x)",
        "go(*x)",
        "go(x, 'a', 'b')",
        "go(x + ' -v')",
    ] {
        assert_eq!(python(&tool(theirs)), runs, "{theirs}");
    }
    for ours in [
        "go(RG, x)",
        "go(RG, words=x)",
        "go('git', x, x)",
        "go(f'git {x}')",
        "go(ctx)",
    ] {
        assert_eq!(python(&tool(ours)), NONE, "{ours}");
    }
    // A field, or an argument's name, that is spelled like the tool's own argument is not it.
    for ours in ["go(ROW.x)", "go(pick(x=OLD))"] {
        assert_eq!(python(&tool(ours)), NONE, "{ours}");
    }
    // A method's own object takes no place.
    let method = "class Desk:\n    def go(self, program, words):\n        subprocess.run([program, words])\n    \
                  @tool\n    def act(self, x):\n        self.go(RG, x)\n    @tool\n    def other(self, x):\n        \
                  self.go(x, 'a')\n";
    assert_eq!(
        python(method),
        ["other runs a command decided while it runs"]
    );
    let js = |call: &str| {
        format!(
            "// child_process\nfunction go(program: string, words = '') {{ spawn(program, [words]); }}\n\
             const act = tool({{ execute: async ({{ x, y: z }}: Args) => {{ {call}; }} }});"
        )
    };
    assert_eq!(typescript(&js("go(x)")), runs);
    assert_eq!(typescript(&js("go(z)")), runs);
    assert_eq!(typescript(&js("go(rg, x)")), NONE);
}

/// Python's `input` waits at a terminal. One of the app's own called `input` does not.
#[test]
fn an_argument_called_input_asks_nobody() {
    let text = "@tool\ndef delete_user(user_id, input):\n    input(user_id)\n    session.delete(user_id)\n";
    assert_eq!(python(text), DELETES);
    let imported = "from forms import input\n".to_owned() + &deletes_after("input('Delete?')");
    assert_eq!(python(&imported), DELETES);
}

/// Short names are used over and over in code made smaller, and an inner function's are not the outer one's.
#[test]
fn an_inner_functions_arguments_are_its_own() {
    let tool = |inner: &str| {
        format!(
            "// child_process\nconst act = tool({{ execute: async (x) => {{ list.map(({inner}) => {inner}.id); \
             spawn(e, [x]); }} }});"
        )
    };
    assert_eq!(typescript(&tool("e")), NONE);
    let within = "// child_process\nconst act = tool({ execute: async (x) => { x.map((e) => spawn(e, [])); } });";
    assert_eq!(
        typescript(within),
        ["act runs a command decided while it runs"]
    );
}

#[test]
fn what_is_made_from_the_models_arguments_is_still_theirs() {
    for theirs in [
        "path = os.path.join(ROOT, x)\n    os.remove(path)",
        "for path in x:\n        os.remove(path)",
        "cmd = x.split()\n    subprocess.run(cmd)",
        "cmd = [x, '--now']\n    subprocess.run(cmd)",
        "subprocess.run(x + ' --now', shell=True)",
        "cur.execute('DELETE FROM users')",
        "sql = f'DELETE FROM {x}'\n    cur.execute(sql)",
    ] {
        let text = format!("@tool\ndef act(x):\n    {theirs}\n");
        assert_eq!(python(&text).len(), 1, "{theirs}");
    }
}

/// The types in a `.ts` file, and the page parts in a `.tsx` one, each spell what the other cannot read.
#[test]
fn every_kind_of_file_a_tool_can_be_in_is_read() {
    let acts =
        "const deleteUser = tool({ execute: async (id) => { await prisma.user.delete(id); } });";
    let types = format!("const id = <string>given;\n{acts}");
    let parts = format!("{acts}\nexport const Page = () => <main><p>Users</p></main>;\n");
    for (name, text) in [
        ("app.js", acts),
        ("app.jsx", &*parts),
        ("app.ts", &*types),
        ("app.tsx", &*parts),
        ("App.TSX", &*parts),
    ] {
        assert_eq!(found(&[(name, text)]), DELETES_JS, "{name}");
    }
}

/// Enough of them that every thread has one.
#[test]
fn the_deepest_files_that_are_parsed_are_read_on_every_thread() {
    let deep = format!(
        "@tool\ndef act(x):\n    y = {}x{}\n    session.delete(y)\n",
        "f(".repeat(450),
        ")".repeat(450)
    );
    let text = &deep;
    assert!(source::read("python", "app.py", "x = 1").is_some());
    let read = sv_frameworks::deep_stack::run("deep", {
        let texts: Vec<_> = (0..64)
            .map(|n| ("python", format!("{n}.py"), text.clone()))
            .collect();
        move || {
            let files = read_each(&texts);
            files.iter().map(|f| f.name.clone()).collect::<Vec<_>>()
        }
    })
    .unwrap();
    let in_order: Vec<_> = (0..64).map(|n| format!("{n}.py")).collect();
    assert_eq!(
        read, in_order,
        "none is too deep to parse, and none is lost"
    );
}

/// A tool inside seven functions is read, and one inside eight is not, so that a file cannot be made to take hours.
#[test]
fn how_many_functions_a_tool_may_be_inside_has_an_end() {
    let inside = |depth: usize| {
        format!(
            "{}const deleteUser = tool({{ execute: async (id) => {{ await prisma.user.delete(id); }} }});{}",
            "function wrap() { ".repeat(depth),
            " }".repeat(depth)
        )
    };
    assert_eq!(typescript(&inside(7)), DELETES_JS);
    assert_eq!(typescript(&inside(8)), NONE);
}

#[test]
fn test_code_is_not_the_app() {
    let text = deletes_after("pass");
    assert_eq!(found(&[("app.py", &text)]), DELETES, "the setup");
    assert_eq!(found(&[("tests/test_app.py", &text)]), NONE);
}
