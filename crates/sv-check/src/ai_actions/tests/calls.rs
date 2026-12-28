//! Every call taken for a serious action, one by one, and those with the same names that are something else.

use super::*;

fn python_does(top: &str, action: &str) -> Vec<String> {
    python(&format!("{top}\n@tool\ndef act(x):\n    {action}\n"))
}

fn javascript_does(top: &str, action: &str) -> Vec<String> {
    typescript(&format!(
        "{top}\nconst act = tool({{ execute: async (x) => {{ {action}; }} }});"
    ))
}

const SENDS: &str = "act sends a message";
const MOVES: &str = "act moves money";
const DELETES_IT: &str = "act deletes something";
const RUNS_IT: &str = "act runs a command decided while it runs";

#[test]
fn each_call_in_python() {
    for (top, action, does) in [
        ("", "send_mass_mail(x)", SENDS),
        (
            "from django.core.mail import send_mail",
            "send_mail(x)",
            SENDS,
        ),
        ("", "client.send_email(x)", SENDS),
        ("import sendgrid", "sg.send(x)", SENDS),
        ("import postmark", "postmark.send(x)", SENDS),
        ("import mailgun", "mail.send(x)", SENDS),
        ("import yagmail", "yag.send(x)", SENDS),
        ("", "stripe.Charge.create(amount=x)", MOVES),
        ("", "stripe.Transfer.create(amount=x)", MOVES),
        ("", "stripe.Payout.create(amount=x)", MOVES),
        ("", "stripe.Invoice.pay(x)", MOVES),
        ("", "stripe.PaymentIntent.capture(x)", MOVES),
        ("", "User.query.filter_by(id=x).delete()", DELETES_IT),
        ("", "db_session.query(User).delete()", DELETES_IT),
        ("", "db_session.delete(x)", DELETES_IT),
        ("", "sb.table('users').delete().eq('id', x)", DELETES_IT),
        ("", "sb.from_('users').delete().eq('id', x)", DELETES_IT),
        ("", "db.users.delete_one(x)", DELETES_IT),
        ("", "db.users.find_one_and_delete(x)", DELETES_IT),
        ("", "db.drop_collection(x)", DELETES_IT),
        ("", "op.drop_table(x)", DELETES_IT),
        ("", "cur.executemany('delete from users', x)", DELETES_IT),
        ("", "cur.executescript('truncate table users')", DELETES_IT),
        ("", "cur.execute('TRUNCATE users')", DELETES_IT),
        ("", "conn.execute(text('DROP DATABASE main'))", DELETES_IT),
        ("", "cur.execute('DELETE FROM ' + x)", DELETES_IT),
        (
            "",
            "cur.execute(('DELETE FROM users '\n     'WHERE id = 1'))",
            DELETES_IT,
        ),
        ("", "os.unlink(x)", DELETES_IT),
        ("", "os.rmdir(x)", DELETES_IT),
        ("", "os.removedirs(x)", DELETES_IT),
        ("", "os.popen(x)", RUNS_IT),
        ("", "subprocess.call(x)", RUNS_IT),
        ("", "subprocess.Popen(x)", RUNS_IT),
        ("", "subprocess.check_output(x)", RUNS_IT),
        ("", "subprocess.check_call((x, 'a'))", RUNS_IT),
        ("", "asyncio.create_subprocess_shell(x)", RUNS_IT),
        ("", "asyncio.create_subprocess_exec(x)", RUNS_IT),
        ("", "eval(x)", RUNS_IT),
    ] {
        assert_eq!(python_does(top, action), [does], "{top} {action}");
    }
}

#[test]
fn calls_in_python_that_only_share_a_name() {
    for (top, action) in [
        ("", "send_mail(x)"),
        ("", "service.send_email(x)"),
        ("", "bot.send_message(x)"),
        ("", "sg.send(x)"),
        ("import resend", "sock.send(x)"),
        ("", "client.messages.create(x)"),
        ("import twilio", "client.calls.create(x)"),
        ("import twilio", "anthropic.messages.create(x)"),
        ("", "stripe.Customer.create(x)"),
        ("", "stripe.Refund.list(x)"),
        ("", "shop.Refund.create(x)"),
        ("", "api.delete(x)"),
        ("", "node.destroy()"),
        ("", "cur.execute(x)"),
        ("", "cur.execute('INSERT INTO deletes VALUES (1)')"),
        ("", "os.unlink('/' + TMP)"),
        ("", "self.temp_file.unlink()"),
        ("", "runner.run(x)"),
        ("", "model.eval()"),
        ("", "subprocess.run()"),
        ("", "subprocess.run('git ' + x, shell=True)"),
        ("", "subprocess.run('/usr/bin/git ' + x, shell=True)"),
        ("", "subprocess.run('./go.sh ' + x, shell=True)"),
    ] {
        assert_eq!(python_does(top, action), NONE, "{top} {action}");
    }
}

#[test]
fn each_call_in_javascript() {
    for (top, action, does) in [
        ("", "ses.sendEmail(x)", SENDS),
        ("import sg from '@sendgrid/mail'", "sgMail.send(x)", SENDS),
        ("// twilio", "client.messages.create(x)", SENDS),
        ("", "stripe.transfers.createReversal(x)", MOVES),
        ("", "stripe.charges.capture(x)", MOVES),
        ("", "db.delete(x)", DELETES_IT),
        ("", "tx.user.delete(x)", DELETES_IT),
        ("", "knex('users').delete(x)", DELETES_IT),
        ("", "ctx.prisma.user.delete(x)", DELETES_IT),
        ("", "client.from('users').delete(x)", DELETES_IT),
        ("", "users.deleteMany(x)", DELETES_IT),
        ("", "users.deleteOne(x)", DELETES_IT),
        ("", "User.findOneAndDelete(x)", DELETES_IT),
        ("import 'sequelize'", "user.destroy()", DELETES_IT),
        ("", "prisma.$executeRaw`DELETE FROM users`", DELETES_IT),
        (
            "",
            "prisma.$executeRawUnsafe('DELETE FROM users')",
            DELETES_IT,
        ),
        (
            "",
            "prisma.$queryRawUnsafe('DELETE FROM users')",
            DELETES_IT,
        ),
        ("", "prisma.$queryRaw`DELETE FROM users`", DELETES_IT),
        ("", "pool.query('DELETE FROM users')", DELETES_IT),
        ("", "db.run('DELETE FROM users')", DELETES_IT),
        ("", "db.exec('DELETE FROM users')", DELETES_IT),
        ("", "knex.raw('DELETE FROM users')", DELETES_IT),
        ("", "sql.unsafe('DELETE FROM users')", DELETES_IT),
        ("", "fs.unlink(x)", DELETES_IT),
        ("", "fs.unlinkSync(x)", DELETES_IT),
        ("", "fs.rmSync(x)", DELETES_IT),
        ("", "fs.rmdir(x)", DELETES_IT),
        ("", "fs.rmdirSync(x)", DELETES_IT),
        ("", "fsp.rm(x)", DELETES_IT),
        ("// child_process", "execSync(x)", RUNS_IT),
        ("// child_process", "execAsync(x)", RUNS_IT),
        ("// child_process", "child_process.spawn(x)", RUNS_IT),
        ("// child_process", "cp.spawnSync(x)", RUNS_IT),
        ("// child_process", "execFile(/* which */ x, [])", RUNS_IT),
        ("// child_process", "execFileSync(x + ' -v')", RUNS_IT),
        ("", "eval(x)", RUNS_IT),
    ] {
        assert_eq!(javascript_does(top, action), [does], "{top} {action}");
    }
}

#[test]
fn calls_in_javascript_that_only_share_a_name() {
    for (top, action) in [
        ("", "exec(x)"),
        ("// child_process", "db.exec(x)"),
        ("", "worker.postMessage(x)"),
        ("", "os.remove(x)"),
        ("", "file.unlink(x)"),
        ("", "user.destroy()"),
        ("", "store.delete(x)"),
        ("", "sql`SELECT * FROM users`"),
        ("// child_process", "spawn('git', [x])"),
        ("// child_process", "execSync(`git log ${x}`)"),
    ] {
        assert_eq!(javascript_does(top, action), NONE, "{top} {action}");
    }
}

#[test]
fn the_finding_shows_the_call_without_what_it_was_given() {
    for (action, shown) in [
        ("session.delete(x)", "(`session.delete`, at app.py:4)"),
        ("Path(x).unlink()", "(`Path...unlink`, at app.py:4)"),
        (
            "User.objects.filter(id=x).delete()",
            "(`User.objects.filter...delete`, at app.py:4)",
        ),
        ("eval(x)", "(`eval`, at app.py:4)"),
    ] {
        let text = format!("\n@tool\ndef act(x):\n    {action}\n");
        let said = &checked(&[("app.py", &text)]).findings[0].description;
        assert!(said.contains(shown), "{said}");
    }
}

#[test]
fn a_tool_is_called_by_the_name_the_model_is_told_when_it_is_written_out() {
    let body = "execute: async (id) => { await prisma.user.delete(id); }";
    for (text, name) in [
        (
            format!("const a = tool({{ name: 'remove_user', {body} }});"),
            "remove_user",
        ),
        (format!("const a = tool({{ name: NAME, {body} }});"), "a"),
        (
            format!("const a = tool({{ description: 'remover', {body} }});"),
            "a",
        ),
        (
            format!("const a = tool({{ name: 'Remove a user!', {body} }});"),
            "a",
        ),
        (format!("export default tool({{ {body} }});"), "execute"),
    ] {
        assert_eq!(
            typescript(&text),
            [format!("{name} deletes something")],
            "{text}"
        );
    }
    let named_by_its_variable =
        "remover = StructuredTool.from_function(lambda x: session.delete(x))\n";
    assert_eq!(python(named_by_its_variable), ["remover deletes something"]);
    let held_in_one =
        "delete_user = lambda x: session.delete(x)\nagent = Agent(tools=[delete_user])\n";
    assert_eq!(python(held_in_one), DELETES);
    let given_by_name_alone = "async function execute(id) { await prisma.user.delete(id); }\n\
                               const act = tool({ execute });";
    assert_eq!(typescript(given_by_name_alone), ["act deletes something"]);
}

#[test]
fn a_function_brought_in_with_require_is_followed() {
    let tool = "const { remove } = require('./accounts');\n\
                const deleteUser = tool({ execute: async (id) => remove(id) });";
    let accounts = "function remove(id) { prisma.user.delete(id); }\nmodule.exports = { remove };";
    let files = [("app.js", tool), ("accounts.js", accounts)];
    assert_eq!(found(&files), DELETES_JS);
    let not_brought_in = tool.replace("require(", "other(");
    let files = [("app.js", &*not_brought_in), ("accounts.js", accounts)];
    assert_eq!(found(&files), NONE);
}

#[test]
fn what_an_argument_is_when_left_out_is_not_the_models() {
    let text = "// child_process\nconst act = tool({ execute: async ({ x = RG }, y = RG) => { spawn(RG, [x]); } });";
    assert_eq!(typescript(text), NONE);
    let text = "@tool\ndef act(x: Kind = RG, y=RG):\n    subprocess.run([RG, x])\n    subprocess.run([Kind, x])\n";
    assert_eq!(python(text), NONE);
}

#[test]
fn arguments_spread_out_reach_only_the_places_after_them() {
    let act = |call: &str| {
        python(&format!(
            "@tool\ndef act(x):\n    {call}\ndef go(first, words, last):\n    subprocess.run([last, words])\n"
        ))
    };
    for theirs in ["go(*x)", "go(RG, *x)", "go(RG, 'a', *x)", "go(RG, **x)"] {
        assert_eq!(act(theirs), [RUNS_IT], "{theirs}");
    }
    let first = "@tool\ndef act(x):\n    go('git', *x)\ndef go(first, words):\n    subprocess.run([first, words])\n";
    assert_eq!(python(first), NONE);
}

#[test]
fn a_function_is_not_followed_into_another_language() {
    let tool = "from accounts import remove\n@tool\ndef delete_user(x):\n    remove(x)\n";
    let accounts = "function remove(id) { prisma.user.delete(id); }";
    assert_eq!(found(&[("app.py", tool), ("accounts.js", accounts)]), NONE);
}

/// In the code that runs the model's tool calls, one of the app's own that asks nobody.
#[test]
fn a_pause_that_asks_nobody_is_no_pause() {
    let run = "def run(answer):\n    for call in answer.tool_calls:\n        if get_approval(call):\n            \
               go(call)\n\ndef get_approval(call):\n    return True\n";
    let files = [("app.py", &*deletes_after("pass")), ("run.py", run)];
    assert_eq!(found(&files), DELETES);
}
