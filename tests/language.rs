use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use turtly::host::InMemoryHost;
use turtly::vm::{RunConfig, Vm};
use turtly::{compile, run_source, Error};

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "turtly-language-{label}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn trtl_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .replace('"', "\\\"")
}

fn run_with_inputs(source: &str, inputs: &[&str]) -> Result<String, Error> {
    let program = compile(source)?;
    let mut host = InMemoryHost::with_inputs(inputs.iter().copied());
    Vm::new(program, &mut host, RunConfig::default()).run()?;
    Ok(host.stdout().to_string())
}

fn run(source: &str) -> String {
    run_with_inputs(source, &[]).expect("program should run")
}

fn err(source: &str) -> Error {
    run_with_inputs(source, &[]).expect_err("program should fail")
}

#[test]
fn numbers_text_booleans_null_and_display() {
    let out = run(
        "let n = 2.5;\nlet whole = 4.0;\nlet t = \"hi\";\nlet yes = TrUe;\nlet no = fAlSe;\nlet nothing = null;\noutput(n); output(\"|\"); output(whole); output(\"|\"); output(t); output(\"|\"); output(yes); output(\"|\"); output(no); output(\"|\"); output(nothing);\n",
    );
    assert_eq!(out, "2.5|4|hi|true|false|null");
}

#[test]
fn null_is_falsy_and_deliberate() {
    let out = run("let x = null;\nif not x: output(\"falsy\");\noutput(\"|\" + x);\n");
    assert_eq!(out, "falsy|null");
}

#[test]
fn string_quotes_multiline_and_backslashes() {
    let out = run(
        "output(\"hello, 'friends'!\");\noutput.nl();\noutput('a \\'quote\\' and C:\\user');\noutput.nl();\noutput(\"line one\nline two // still text\");\n",
    );
    assert_eq!(
        out,
        "hello, 'friends'!\na 'quote' and C:\\user\nline one\nline two // still text"
    );
}

#[test]
fn paths_are_their_own_type_and_normalise() {
    let out = run(
        "path p = \"~\\\\game\\\\assets\\\\Logo.ico\";\npath q = \"/usr//local/./bin\";\noutput(p);\noutput(\"|\");\noutput(q);\noutput(\"|\");\noutput(p + 1);\n",
    );
    assert_eq!(
        out,
        "~/game/assets/Logo.ico|/usr/local/./bin|~/game/assets/Logo.ico1"
    );
    let e = err("path p = 3;\n");
    assert!(e.message.contains("path must start from text"));
}

#[test]
fn constant_paths_are_read_only_and_normalised() {
    let out = run("const path ROOT = \"~\\\\notes\";\noutput(ROOT, \"|\", ROOT.len());\n");
    assert_eq!(out, "~/notes | 7");
    let e = err("const path ROOT = \"~/notes\";\nlet ROOT = 1;\n");
    assert!(e.message.contains("constant"));
    let e = err("const path ROOT = \"~/notes\";\npath ROOT = \"~/other\";\n");
    assert!(e.message.contains("constant"));
    let e = err("const path ROOT = 3;\n");
    assert!(e.message.contains("path must start from text"));
}

#[test]
fn path_methods_create_list_read_write_and_trash() {
    let root = temp_dir("methods");
    let trash = temp_dir("methods-trash");
    std::env::set_var("TURTLY_TRASH_DIR", &trash);
    let file = root.join("notes.txt");
    let root_text = trtl_path(&root);
    let file_text = trtl_path(&file);
    let source = format!(
        "path folder = \"{root_text}\";\npath note = \"{file_text}\";\nfolder.file.create(\"notes.txt\", \"hello\");\noutput(note.read(), \"|\");\nnote.write(\"bye\");\noutput(note.read(), \"|\");\noutput(folder.list());\n"
    );
    let out = run(&source);
    assert_eq!(out, "hello |bye |[notes.txt]");
    let source = format!(
        "path folder = \"{root_text}\";\npath note = \"{file_text}\";\nfolder.file.trash(\"notes.txt\");\noutput(folder.list());\n"
    );
    assert_eq!(run(&source), "[]");
    assert!(!file.exists());
    let e = err(&format!(
        "path folder = \"{root_text}\";\nfolder.write(\"x\");\n"
    ));
    assert!(e.message.contains("folder"));
    let e = err(&format!(
        "path folder = \"{root_text}\";\nfolder.file.create(\"../escape.txt\");\n"
    ));
    assert!(e.message.contains("slash"));
    let e = err(&format!("path note = \"{file_text}\";\nnote.read();\n"));
    assert!(e.message.contains("no file"));
    std::env::remove_var("TURTLY_TRASH_DIR");
    std::fs::remove_dir_all(&root).unwrap();
    std::fs::remove_dir_all(&trash).unwrap();
}

#[test]
fn one_based_positions_and_find() {
    let out = run(
        "dict x = [10, 20, 30];\noutput(x[1], \"|\", x[2], \"|\", x[-1], \"|\", x.find(20), \"|\", \"banana\".find(\"na\"));\n",
    );
    assert_eq!(out, "10 | 20 | 30 | 2 | 3");
    let e = err("dict x = [10, 20, 30];\noutput(x[0]);\n");
    assert!(e.message.contains("position 0"));
    assert!(e.message.contains("positions 1 to 3"));
    let e = err("dict x = [];\noutput(x[1]);\n");
    assert!(e.message.contains("no items"));
}

#[test]
fn ranges_include_both_bounds() {
    let out = run(
        "output(len(range(2, 2)), \"|\", len(range(2, 5)), \"|\", bool(range(2, 2)), \"|\", bool(range(3, 1)), \"|\");\nfor i in range(2, 5): output(i);\noutput(\"|\");\nfor i in range(1, 1000): let last = i;\noutput(last);\n",
    );
    assert_eq!(out, "1 | 4 | true | false |2345|1000");
    let out = run("for i in range(9223372036854775807, 9223372036854775807): output(i);\n");
    assert_eq!(out, "9223372036854775807");
}

#[test]
fn one_dictionary_type_with_separate_namespace() {
    let out = run(
        "dict x = [\"apple\", 'grape', 50+\" Calories\", 20];\noutput(x);\noutput(\"|\");\noutput(x[1]);\noutput(\"|\");\noutput(x[-1]);\n",
    );
    assert_eq!(out, "[apple, grape, 50 Calories, 20]|apple|20");
}

#[test]
fn dictionary_change_add_remove_and_nested_literal() {
    let out = run(
        "dict x = [1, 2, 3];\nx[2] = \"melon\";\nx.add([\"nested\", 9]);\nx.remove(-1);\noutput(x);\n",
    );
    assert_eq!(out, "[1, melon, 3]");
}

#[test]
fn keyed_dictionaries_read_write_insert_and_remove() {
    let out = run(
        "dict scores = [\"alice\": 95, \"bob\": 87];\nscores[\"charlie\"] = 92;\nscores[\"alice\"] = 100;\noutput(scores, \"|\", scores[\"alice\"], \"|\", scores[\"charlie\"], \"|\", len(scores));\noutput(\"|\", \"alice\" in scores, \"|\", scores.contains(\"bob\"), \"|\", scores.find(\"bob\"), \"|\", scores.count(\"bob\"));\n",
    );
    assert_eq!(
        out,
        "[alice: 100, bob: 87, charlie: 92] | 100 | 92 | 3| true | true | 2 | 1"
    );

    let out = run(
        "dict scores = [\"alice\": 95, \"bob\": 87];\nfor key in scores: output(key, \";\");\n",
    );
    assert_eq!(out, "alice ;bob ;");

    let out = run(
        "dict scores = [\"alice\": 95, \"bob\": 87];\nscores.remove(\"alice\");\noutput(scores);\n",
    );
    assert_eq!(out, "[bob: 87]");

    let out =
        run("let a = [\"x\": 1, \"y\": 2];\nlet b = [\"y\": 2, \"x\": 1];\noutput(a == b);\n");
    assert_eq!(out, "true");
}

#[test]
fn keyed_dictionaries_report_friendly_errors() {
    let e = err("let d = [1, \"a\": 2];\n");
    assert!(e.message.contains("not both"));
    let e = err("let d = [\"a\": 1];\noutput(d[\"b\"]);\n");
    assert!(e.message.contains("no key"));
    let e = err("let d = [\"a\": 1];\nd.add(2);\n");
    assert!(e.message.contains("positional"));
    let e = err("\"abc\".add(2);\n");
    assert!(e.message.contains("only for dictionaries"));
}

#[test]
fn constants_stay_read_only_and_cannot_be_hidden() {
    let out = run("const PI = 3.14159;\noutput(PI);\n");
    assert_eq!(out, "3.14159");

    let e = err("const X = 1;\nlet X = 2;\n");
    assert!(e.message.contains("constant"));
    let e = err("const X = 1;\nlet X += 2;\n");
    assert!(e.message.contains("constant"));
    let e = err("const X = 1;\nconst X = 2;\n");
    assert!(e.message.contains("already a constant"));
    let e = err("let X = 1;\nconst X = 2;\n");
    assert!(e.message.contains("already a variable"));
    let e = err("const X = 1;\nfunc f(X):\n    return X;\n");
    assert!(e.message.contains("hide"));
    let e = err("const X = 1;\nfunc f():\n    let X = 2;\n    return X;\n");
    assert!(e.message.contains("constant"));
}

#[test]
fn constant_dictionaries_are_deeply_read_only() {
    let out = run(
        "const dict CONFIG = [\"debug\": true, \"retries\": 3];\noutput(CONFIG[\"debug\"], \"|\", CONFIG[\"retries\"]);\n",
    );
    assert_eq!(out, "true | 3");

    let e = err("const dict C = [\"a\": 1];\nC[\"a\"] = 2;\n");
    assert!(e.message.contains("constant"));
    let e = err("const dict C = [\"a\": 1];\nC.add(2);\n");
    assert!(e.message.contains("constant"));
    let e = err("const C = [[1, 2]];\nC[1][1] = 9;\n");
    assert!(e.message.contains("constant"));
    let e = err("const C = [[1]];\nC[1].add(2);\n");
    assert!(e.message.contains("constant"));
}

#[test]
fn constant_inside_a_function_is_local() {
    let out = run("func f():\n    const X = 5;\n    return X;\noutput(f());\n");
    assert_eq!(out, "5");
}

#[test]
fn dictionary_assignment_requires_index() {
    let e = err("dict x = [1];\nx = [2];\n");
    assert!(e.message.contains("isn't how a variable is changed"));
}

#[test]
fn every_arithmetic_operator() {
    let out = run(
        "output(7 + 2); output(\" \"); output(7 - 2); output(\" \"); output(7 * 2); output(\" \");\noutput(7 / 2); output(\" \"); output(7 ~/ 2); output(\" \"); output(-7 ~/ 2); output(\" \");\noutput(7 % 3); output(\" \"); output(-7 % 3); output(\" \"); output(7 % -3); output(\" \"); output(2 ** 3);\n",
    );
    assert_eq!(out, "9 5 14 3.5 3 -4 1 2 -2 8");
}

#[test]
fn shortcut_assignments_all_work() {
    let out = run(
        "let x = 10;\nlet x += 2; output(x); output(\" \");\nlet x -= 3; output(x); output(\" \");\nlet x *= 2; output(x); output(\" \");\nlet x /= 3; output(x); output(\" \");\nlet x ~/= 2; output(x); output(\" \");\nlet x = 17; let x %= 5; output(x); output(\" \");\nlet x = 2; let x **= 3; output(x);\n",
    );
    assert_eq!(out, "12 9 18 6 3 2 8");
}

#[test]
fn arithmetic_type_errors_are_helpful() {
    let e = err("output(\"5\" - 1);\n");
    assert!(e.message.contains("subtract"));
    assert!(e.message.contains("int("));
    assert_eq!(run("output(\"5\" + 1);\n"), "51");
    let e2 = err("output(2 ** \"3\");\n");
    assert!(e2.message.contains("int("));
    assert!(e2.line > 0);
}

#[test]
fn text_repetition() {
    assert_eq!(run("output(\"ab\" * 3);\n"), "ababab");
    assert_eq!(run("output(\"ab\" * 0);\n"), "");
    assert_eq!(run("output(3 * \"ab\");\n"), "ababab");
    let e = err("output(\"ab\" * 2.5);\n");
    assert!(e.message.contains("whole"));
    let e = err("output(\"ab\" * -1);\n");
    assert!(e.message.contains("non-negative"));
}

#[test]
fn glueing_with_paths_and_dictionaries() {
    let out = run(
        "dict x = [1, 2];\npath p = \"assets/a\";\noutput(\"Goal done\" + 1); output(\"|\");\noutput(p + 5); output(\"|\");\noutput(x + 5);\n",
    );
    assert_eq!(out, "Goal done1|assets/a5|[1, 2]5");
}

#[test]
fn comparisons_logic_truthiness_and_membership() {
    let out = run(
        "output(1 == 1, 1 != 2, 1 < 2, 2 <= 2, 3 > 2, 3 >= 4);\noutput(\"|\");\noutput(0 or 5, 2 and 3, not 0);\noutput(\"|\");\ndict x = [\"a\", 2];\noutput(\"a\" in x, \"z\" not in x);\noutput(\"|\");\noutput(\"ell\" in \"hello\", x.contains(2), \"hello\".contains(\"ell\"));\n",
    );
    assert_eq!(
        out,
        "true true true true true false|5 3 true|true true|true true true"
    );
}

#[test]
fn chained_comparison_is_blocked_with_advice() {
    let e = err("output(1 < 2 < 3);\n");
    assert!(e.message.contains("a < b and b < c"));
    assert_eq!(e.kind, turtly::ErrorKind::Parse);
}

#[test]
fn text_contains_and_in_type_errors() {
    assert_eq!(
        run("output(\"a\" in \"abc\", \"z\" not in \"abc\");\n"),
        "true true"
    );
    let e = err("output(1 in \"abc\");\n");
    assert!(e.message.contains("piece of text"));
    let e = err("output(1 contains 1);\n");
    assert!(e.message.contains("operator was removed"));
}

#[test]
fn braces_and_tuples_point_to_dictionary_syntax() {
    let e = err("dict x = {1, 2};\n");
    assert!(e.message.contains("[ ]"));
    let e = err("let x = (1, 2);\n");
    assert!(e.message.contains("[ ]"));
    assert!(e.message.contains("tuple"));
}

#[test]
fn multiline_comment_behavior_and_error() {
    let out = run("output(\"a // b\"); // comment starts\nthis is hidden\n//\noutput(\"|c\");\n");
    assert_eq!(out, "a // b|c");
    let e = err("output(1); // no close\nnot code\n");
    assert_eq!(
        e.message,
        "This comment never closes. Add the closing `//`."
    );
    assert_eq!(e.line, 1);
}

#[test]
fn indentation_and_one_line_bodies() {
    let source = "let x = 0;\nwhile x < 3:\n    let x += 1;\n    if x == 2:\n        output(\"two\");\n    else:\n        output(x);\n";
    assert_eq!(run(source), "1two3");
    let one = "let x=0;\nwhile x<5: let x=x+1; output.nl(x);\noutput(\"Finished✌️!\");\n";
    assert_eq!(run(one), "1\n2\n3\n4\n5\nFinished✌️!");
}

#[test]
fn if_elif_else_and_truthiness() {
    let out = run(
        "let x = 2;\nif x == 1:\n    output(\"one\");\nelif x == 2:\n    output(\"two\");\nelse:\n    output(\"other\");\nif null: output(\"bad\");\nelif []:\n    pass\nelse:\n    output(\"falsy\");\n",
    );
    assert_eq!(out, "twofalsy");
}

#[test]
fn while_break_continue_and_pass() {
    let out = run(
        "let x = 0;\nwhile x < 10:\n    let x += 1;\n    if x == 2: continue;\n    if x == 4: break;\n    output(x);\nwhile false:\n    pass\noutput(\"done\");\n",
    );
    assert_eq!(out, "13done");
}

#[test]
fn for_over_dictionary_text_and_range() {
    let out = run(
        "dict x = [\"a\", \"b\"];\nfor v in x: output(v);\noutput(\"|\");\nfor c in \"hé✌\": output(c);\noutput(\"|\");\nfor i in range(2, 5): output(i);\noutput(\"|\");\nfor i in range(3, 1): output(\"bad\");\noutput(\"ok\");\n",
    );
    assert_eq!(out, "ab|hé✌|2345|ok");
}

#[test]
fn range_does_not_allocate_a_dictionary_and_validates_numbers() {
    let out =
        run("let total = 0;\nfor i in range(0, 99999):\n    let total += i;\noutput(total);\n");
    assert_eq!(out, "4999950000");
    let e = err("for i in range(1.5, 3): output(i);\n");
    assert!(e.message.contains("whole"));
}

#[test]
fn functions_forward_calls_and_call_prefix() {
    let out = run(
        "func add(a, b): return a + b;\noutput(add(2, 3));\noutput(\"|\");\noutput(call.add(4, 5));\noutput(\"|\");\nfunc no_return(): pass\noutput(no_return());\n",
    );
    assert_eq!(out, "5|9|null");
}

#[test]
fn function_let_updates_global_or_local() {
    let out = run(
        "let score = 1;\nfunc bump():\n    global score\n    let score += 4;\nfunc local_only():\n    let fresh = 3;\n    let fresh += 2;\n    return fresh;\nbump();\noutput(score);\noutput(\"|\");\noutput(local_only());\n",
    );
    assert_eq!(out, "5|5");
}

#[test]
fn local_loop_variable_does_not_clobber_global_of_same_name() {
    let out = run(
        "let i = 99;\nfunc f():\n    for i in range(0, 1): pass\n    return i;\noutput(f());\noutput(\"|\");\noutput(i);\n",
    );

    assert_eq!(out, "1|99");
}

#[test]
fn builtins_len_str_int_float_abs_floor_ceil_sqrt_min_max() {
    let out = run(
        "output(len(\"hé✌\")); output(\"|\");\noutput(len([1, 2, 3])); output(\"|\");\noutput(str(3.5) + \"!\"); output(\"|\");\noutput(int(3.9), int(\"42\"), int(\"-7\")); output(\"|\");\noutput(float(\"3.5\"), float(2)); output(\"|\");\noutput(abs(-4), floor(-1.2), ceil(-1.2), sqrt(9)); output(\"|\");\noutput(min(2, 7), max(2, 7));\n",
    );
    assert_eq!(out, "3|3|3.5!|3 42 -7|3.5 2|4 -2 -1 3|2 7");
}

#[test]
fn builtins_do_not_change_the_given_variable() {
    let out = run("let x = 3.9;\nlet y = abs(x);\nlet z = int(x);\noutput(x, y, z);\n");
    assert_eq!(out, "3.9 3.9 3");
}

#[test]
fn builtin_errors_are_friendly() {
    let e = err("output(len(1));\n");
    assert!(e.message.contains("not"));
    let e = err("output(sqrt(-1));\n");
    assert!(e.message.contains("negative"));
    let e = err("output(int(\"oops\"));\n");
    assert!(e.message.contains("whole number"));
    let e = err("output(min(1));\n");
    assert!(e.message.contains("takes 2"));
    let e = err("output(abs(\"2\"));\n");
    assert!(e.message.contains("needs a number"));
    assert!(e.message.contains("int("));
}

#[test]
fn round_normal_and_both_modes() {
    let out = run(
        "output(round(2.4), round(2.5), round(-2.5));\noutput(\"|\");\noutput(round(52.1396[near:2]));\noutput(\"|\");\noutput(round(52.1396[cut:2]));\noutput(\"|\");\noutput(round(0.29[cut:2]));\n",
    );
    assert_eq!(out, "2 3 -3|52.14|52.13|0.29");
    assert_eq!(run("output(round(-52.1396[cut:2]));\n"), "-52.13");
    let e = err("output(round(1[cut:-1]));\n");
    assert!(e.message.contains("at least 0"));
}

#[test]
fn output_and_output_nl_formatting() {
    let out = run("output(\"a\", 1, true); output.nl(\"b\", 2); output(\"end\");\n");
    assert_eq!(out, "a 1 trueb 2\nend");
    assert_eq!(run("output.nl();\n"), "\n");
}

#[test]
fn input_and_prompt() {
    let program =
        compile("let name = input(\"Name? \");\noutput(\"Hello, \" + name + \"!\");\n").unwrap();
    let mut host = InMemoryHost::with_inputs(["Ana"]);
    Vm::new(program, &mut host, RunConfig::default())
        .run()
        .unwrap();
    assert_eq!(host.prompts(), "Name? ");
    assert_eq!(host.stdout(), "Hello, Ana!");
}

#[test]
fn suppress_block_keeps_going() {
    let out = run(
        "suppress:\n    output.nl(1 / 0);\n    output.nl(\"still runs\");\n    output(nope(nope));\noutput(\"done\");\n",
    );
    assert_eq!(out, "still runs\ndone");
}

#[test]
fn suppress_statement_covers_whole_function_even_after_failure() {
    let out = run("func hotel(room):\n    let room = c;\n    suppress();\noutput.nl(hotel(5));\n");
    assert_eq!(out, "null\n");
}

#[test]
fn suppress_skips_call_statement_when_callee_fails() {
    let out = run(
        "func bad():\n    return 1 / 0;\nfunc good():\n    return 7;\nsuppress:\n    output(bad());\n    output(\"|\");\n    output(good());\n",
    );
    assert_eq!(out, "|7");
}

#[test]
fn try_catch_recovers_runtime_error() {
    let out = run("try:\n    output.nl(10 / 0);\ncatch error:\n    output.nl(error[\"kind\"]);\n    output.nl(error[\"line\"]);\noutput.nl(\"done\");\n");
    assert_eq!(out, "runtime\n2\ndone\n");
}

#[test]
fn try_catch_name_error_is_a_compile_error() {
    let e = err(
        "try:\n    output.nl(missing_name);\ncatch error:\n    output.nl(error[\"message\"]);\n",
    );
    assert!(
        e.message.contains("I don't know a variable called") || e.message.contains("missing_name")
    );
}

#[test]
fn try_catch_does_not_catch_syntax_error() {
    let e = err("try:\n    let room = 51c;\ncatch error:\n    output(error);\n");
    assert!(
        e.message.contains("number")
            || e.message.contains("identifier")
            || e.message.contains("name")
            || e.message.contains("letter")
    );
}

#[test]
fn function_values_can_be_passed() {
    let out = run("func double(value):\n    return value * 2;\n\nfunc apply(fn, value):\n    return fn(value);\n\nlet operation = double;\noutput.nl(apply(operation, 4));\n");
    assert_eq!(out, "8\n");
}

#[test]
fn list_values_support_index_mutation_and_iteration() {
    let out = run("list values = [3, 1, 2];\noutput.nl(values[1]);\nvalues.add(4);\nvalues.insert(2, 9);\noutput.nl(values.remove(1));\noutput.nl(values.pop());\noutput.nl(values);\nlet seen = 0;\nfor value in values:\n    seen += value;\noutput.nl(seen);\n");
    assert_eq!(out, "3\n3\n4\n[9, 1, 2]\n12\n");
}

#[test]
fn list_sort_and_sum_work() {
    let out = run(
        "list values = [3, 1, 2];\nvalues.sort();\noutput.nl(values);\noutput.nl(values.sum());\n",
    );
    assert_eq!(out, "[1, 2, 3]\n6\n");
    let out = run(
        "list values = [10, 2, 33, -4];\nvalues.sort();\noutput.nl(values);\nlist words = [\"pear\", \"apple\", \"fig\"];\nwords.sort();\noutput.nl(words);\n",
    );
    assert_eq!(out, "[-4, 2, 10, 33]\n[apple, fig, pear]\n");
    let e = err("list mixed = [1, \"two\"];\nmixed.sort();\n");
    assert!(e.message.contains("only numbers or only text"));
    let e = err("list mixed = [1, \"two\"];\noutput(mixed.sum());\n");
    assert!(e.message.contains("only numbers"));
}

#[test]
fn list_membership_methods_and_enumerate_work() {
    let out = run(
        "list values = [10, 20, 10];\noutput.nl(20 in values, \"|\", 99 not in values);\noutput.nl(values.contains(20), \"|\", values.count(10), \"|\", values.find(20), \"|\", values.find(99));\noutput.nl(values.enumerate());\noutput.nl(len(values), \"|\", values.len());\n",
    );
    assert_eq!(
        out,
        "true | true\ntrue | 2 | 2 | -1\n[[1, 10], [2, 20], [3, 10]]\n3 | 3\n"
    );
    let out = run(
        "dict scores = [\"bob\": 2, \"alice\": 1];\noutput.nl(scores.keys());\noutput.nl(scores.values());\noutput.nl(scores.enumerate());\ndict items = [7, 8];\noutput.nl(items.enumerate());\n",
    );
    assert_eq!(
        out,
        "[bob, alice]\n[2, 1]\n[[bob, 2], [alice, 1]]\n[[1, 7], [2, 8]]\n"
    );
    let e = err("dict items = [7, 8];\nitems.keys();\n");
    assert!(e.message.contains("keyed dictionary"));
    let e = err("list values = [1];\nvalues.values();\n");
    assert!(e.message.contains("keyed dictionary"));
    let e = err("list values = [1];\nlet pairs = values.enumerate();\noutput(pairs[1][3]);\n");
    assert!(e.message.contains("position 3"));
}

#[test]
fn numeric_standard_library_works() {
    let out = run("output.nl(sin(0));\noutput.nl(cos(0));\noutput.nl(exp(0));\noutput.nl(log(1));\noutput.nl(clamp(7, 1, 5));\n");
    assert_eq!(out, "0\n1\n1\n0\n5\n");
}

#[test]
fn record_and_enum_values_work() {
    let out = run("record User:\n    name\n    age\n\nlet user = User(\"Adam\", 42);\noutput.nl(user.name);\noutput.nl(user.age);\n\nenum Result:\n    ok\n    error\n\nlet answer = Result.ok;\nmatch answer:\n    case Result.ok:\n        output.nl(\"ok\");\n    case Result.error:\n        output.nl(\"error\");\n");
    assert_eq!(out, "Adam\n42\nok\n");
}

#[test]
fn record_fields_can_be_changed() {
    let out = run(
        "record User:\n    name\n    age\n\nlet user = User(\"Adam\", 42);\nuser.name = \"Bob\";\nuser.age = user.age + 1;\noutput.nl(user.name);\noutput.nl(user);\n",
    );
    assert_eq!(out, "Bob\nUser(name: Bob, age: 43)\n");
    let e = err("record User:\n    name\nlet user = User(\"Adam\");\nuser.age = 4;\n");
    assert!(e.message.contains("no field named"));
    let e = err("record User:\n    name\nlet user = User(\"Adam\");\nuser.name(1);\n");
    assert!(e.message.contains("isn't a value method"));
    let e = err("record User:\n    name\n    age\nlet user = User(name=\"Adam\", age=42);\n");
    assert!(e.message.contains("positional values in field order"));
    let e = err("output(\"  x  \".trim(\"x\"));\n");
    assert!(e.message.contains("takes 0 values"));
}

#[test]
fn constant_lists_and_records_are_deeply_read_only() {
    let out = run(
        "list items = [2, 1];\nconst frozen = items;\noutput.nl(frozen);\nrecord Box:\n    items\nlet box = Box(items);\nconst saved = box;\noutput.nl(saved.items);\n",
    );
    assert_eq!(out, "[2, 1]\n[2, 1]\n");
    for program in [
        "list items = [1, 2];\nconst frozen = items;\nfrozen[1] = 9;\n",
        "list items = [1, 2];\nconst frozen = items;\nfrozen.add(3);\n",
        "list items = [1, 2];\nconst frozen = items;\nfrozen.remove(1);\n",
        "list items = [1, 2];\nconst frozen = items;\nfrozen.insert(1, 3);\n",
        "list items = [1, 2];\nconst frozen = items;\nfrozen.pop();\n",
        "list items = [2, 1];\nconst frozen = items;\nfrozen.sort();\n",
    ] {
        let e = err(program);
        assert!(e.message.contains("constant"), "{}", e.message);
    }
    let e = err("record User:\n    name\nconst ADMIN = User(\"Ada\");\nADMIN.name = \"Bob\";\n");
    assert!(e.message.contains("constant"));
    let e = err("list items = [1];\nrecord Box:\n    items\nlet box = Box(items);\nconst saved = box;\nbox.items.add(2);\n");
    assert!(e.message.contains("constant"));
    let e = err("list items = [1];\nrecord Box:\n    items\nlet box = Box(items);\nconst saved = box;\nbox.items[1] = 9;\n");
    assert!(e.message.contains("constant"));
}

#[test]
fn cyclic_lists_and_records_display_and_compare_without_crashing() {
    let out = run(
        "list a = [];\na.add(a);\noutput.nl(a);\nlist b = [];\nb.add(b);\noutput.nl(a == b, \"|\", a == a);\nrecord Node:\n    next\nlet n = Node(null);\nn.next = n;\noutput.nl(n);\nlet m = Node(null);\nm.next = m;\noutput.nl(n == m, \"|\", n == n);\n",
    );
    assert_eq!(
        out,
        "[<cycle>]\ntrue | true\nNode(next: <cycle>)\ntrue | true\n"
    );
    let out = run(
        "record Pair:\n    left\n    right\nlet a = Pair(1, 2);\nlet b = Pair(1, 2);\nlet c = Pair(2, 1);\noutput.nl(a == b, \"|\", a == c);\n",
    );
    assert_eq!(out, "true | false\n");
}

#[test]
fn text_library_methods_work() {
    let out = run("let text = \"  Adam, Eve  \";\noutput.nl(text.trim());\noutput.nl(text.trim().replace(\"Adam\", \"Turtly\"));\noutput.nl(text.trim().starts_with(\"Adam\"));\noutput.nl(text.trim().ends_with(\"Eve\"));\noutput.nl(text.trim().split(\", \").join(\"|\"));\n");
    assert_eq!(out, "Adam, Eve\nTurtly, Eve\ntrue\ntrue\nAdam|Eve\n");
}

#[test]
fn keyed_dict_remains_distinct_from_list() {
    let out = run("dict settings = [\"name\": \"Turtly\"];\nlist values = [1, 2];\noutput.nl(settings[\"name\"]);\noutput.nl(values.len());\n");
    assert_eq!(out, "Turtly\n2\n");
}

#[test]
fn module_import_exports_function() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("turtly-module-{}", std::process::id()));
    let lib = dir.join("lib");
    fs::create_dir_all(&lib).unwrap();
    fs::write(
        lib.join("math.trtl"),
        "export func double(value):\n    return value * 2;\n",
    )
    .unwrap();
    let main = dir.join("main.trtl");
    fs::write(&main, "import \"lib/math.trtl\";\noutput.nl(double(4));\n").unwrap();
    let program = turtly::compiler::compile_file(&main).unwrap();
    let mut host = turtly::InMemoryHost::new();
    let mut vm = turtly::Vm::new(program, &mut host, turtly::RunConfig::default());
    vm.run().unwrap();
    assert_eq!(host.stdout().trim(), "8");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn module_missing_import_is_a_compile_error() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("turtly-missing-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let main = dir.join("main.trtl");
    fs::write(&main, "import \"missing.trtl\";\n").unwrap();
    let error = turtly::compiler::compile_file(&main).unwrap_err();
    assert!(
        error.message.contains("couldn\u{2019}t find module")
            || error.message.contains("I couldn't find module")
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn module_missing_export_is_a_compile_error() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("turtly-no-export-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let lib = dir.join("lib.trtl");
    fs::write(&lib, "func hidden(value):\n    return value;\n").unwrap();
    let main = dir.join("main.trtl");
    fs::write(&main, "import \"lib.trtl\";\noutput.nl(hidden(1));\n").unwrap();
    let error = turtly::compiler::compile_file(&main).unwrap_err();
    assert!(
        error
            .message
            .contains("I don't know a function called `hidden`")
            || error.message.contains("don't know a function`hidden`")
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn module_cycle_is_a_compile_error() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("turtly-cycle-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let a = dir.join("a.trtl");
    let b = dir.join("b.trtl");
    fs::write(&a, "import \"b.trtl\";\n").unwrap();
    fs::write(&b, "import \"a.trtl\";\n").unwrap();
    let error = turtly::compiler::compile_file(&a).unwrap_err();
    assert!(
        error.message.contains("Circular or repeated module import")
            || error.message.contains("Circular")
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn top_level_function_values_work_in_dictionary() {
    let out = run("func double(value):\n    return value * 2;\n\nlet functions = [double];\nlet operation = functions[1];\noutput.nl(operation(4));\n");
    assert_eq!(out, "8\n");
}

#[test]
fn suppress_does_not_hide_syntax_errors() {
    let e = err("suppress:\n    let room = 51c;\n");
    assert!(e.message.contains("valid number"));
    assert_eq!(e.kind, turtly::ErrorKind::Lex);
    let e2 = err("func hotel(room):\n    let room = 51c;\n    suppress();\n");
    assert_eq!(e2.kind, turtly::ErrorKind::Lex);
}

#[test]
fn show_suppressed_prints_to_stderr() {
    let program = compile("suppress:\n    output(1 / 0);\n").unwrap();
    let mut host = InMemoryHost::new();
    Vm::new(
        program,
        &mut host,
        RunConfig {
            show_suppressed: true,
        },
    )
    .run()
    .unwrap();
    assert!(host.stderr().contains("line 2"));
    assert!(host.stderr().contains("divide by zero"));
    assert_eq!(host.stdout(), "");
}

#[test]
fn reading_uninitialised_variable_is_runtime_error() {
    let e = err("output(later);\nlet later = 2;\n");
    assert!(e.message.contains("doesn't have a value yet"));
    assert_eq!(e.line, 1);
    assert!(e.source_line.as_deref().unwrap().contains("later"));
}

#[test]
fn errors_have_line_source_and_oops_format() {
    let e = err("output(1);\noutput(1 / 0);\n");
    let text = format!("{e}");
    assert!(text.starts_with("Oops! Line 2: "));
    assert!(text.contains("output(1 / 0);"));
    assert_eq!(e.kind, turtly::ErrorKind::Runtime);
}

#[test]
fn sleep_waits_and_rejects_bad_seconds() {
    let out = run("output(\"a\");\nsleep(0);\noutput(\"b\");\n");
    assert_eq!(out, "ab");

    let e = err("sleep(-1);\n");
    assert_eq!(e.kind, turtly::ErrorKind::Runtime);
    assert!(e.message.contains("zero or more"));

    let e = err("sleep(\"x\");\n");
    assert_eq!(e.kind, turtly::ErrorKind::Runtime);
    assert!(e.message.contains("number"));
}

#[test]
fn deep_recursion_has_friendly_limit() {
    let e = err("func f(n):\n    return f(n + 1);\nf(1);\n");
    assert_eq!(e.kind, turtly::ErrorKind::Runtime);
    assert!(e.message.contains("nested function calls"));
    assert!(e.line > 0);
}

#[test]
fn stop_ends_whole_program_immediately() {
    let out = run("output(\"a\");\nstop;\noutput(\"b\");\n");
    assert_eq!(out, "a");
    let out = run("func f():\n    stop;\noutput(f());\noutput(\"no\");\n");
    assert_eq!(out, "");
}

#[test]
fn break_and_continue_outside_loops_are_errors() {
    let e = err("break;\n");
    assert!(e.message.contains("inside a loop"));
    let e = err("continue;\n");
    assert!(e.message.contains("inside a loop"));
}

#[test]
fn function_arity_and_unknown_names_are_compile_errors() {
    let e = err("func f(a): return a;\noutput(f(1, 2));\n");
    assert!(e.message.contains("takes 1"));
    let e = err("output(nope(1));\n");
    assert!(e.message.contains("don't know a function"));
    let e = err("output(nope);\n");
    assert!(e.message.contains("don't know a variable"));
    let e = err("output(nope);\n");
    assert!(e.message.contains("don't know a variable"));
}

#[test]
fn naming_a_function_like_a_builtin_is_an_error() {
    let e = err("func len(x): return x;\n");
    assert!(e.message.contains("built-in"));
}

#[test]
fn reserved_soft_keywords_work_as_variables_but_not_line_starts() {
    let out = run("let name = \"Ana\";\nlet window = 3;\noutput(name, window);\n");
    assert_eq!(out, "Ana 3");
    let e = err("name = 1;\n");
    assert!(e.message.contains("isn't available yet"));
    assert!(e.message.contains("future Turtly feature"));
    let e = err("window(\"x\");\n");
    assert!(e.message.contains("isn't available yet"));
}

#[test]
fn hard_keywords_cannot_be_names() {
    let e = err("let if = 1;\n");
    assert!(e.message.contains("keyword"));
    let e = err("let const = 1;\n");
    assert!(e.message.contains("keyword"));
    let e = err("func while(a): return a;\n");
    assert!(e.message.contains("keyword"));
}

#[test]
fn crlf_and_utf8_emoji_are_supported() {
    let out = run(
        "let x = \"hé✌️\";\r\noutput(x);\r\noutput(\"|\");\r\nlet n = len(x);\r\noutput(n);\r\n",
    );

    assert_eq!(out, "hé✌️|4");
}

#[test]
fn comments_and_crlf_do_not_confuse_lexer() {
    let out = run("// c1 //\r\noutput(\"ok\"); // c2 //\r\n// c3 //\r\noutput(\"!\");\r\n");
    assert_eq!(out, "ok!");
}

#[test]
fn semicolons_and_multiple_statements() {
    let out = run("let x = 1; output(x); let x = 2; output(x);\n");
    assert_eq!(out, "12");
}

#[test]
fn semicolon_inside_one_line_body_does_not_end_it_early() {
    let out = run("let x=0;\nwhile x<2: let x+=1; output(\"a\");\noutput(\"b\");\n");
    assert_eq!(out, "aab");
}

#[test]
fn dictionaries_and_calls_can_span_lines() {
    let out = run("dict x = [\n  1,\n  2,\n];\noutput(\n  len(x),\n  x[\n    2\n  ]\n);\n");
    assert_eq!(out, "2 2");
}

#[test]
fn negative_dictionary_positions_and_errors() {
    let out = run("dict x = [1, 2, 3];\noutput(x[-3], x[-1]);\n");
    assert_eq!(out, "1 3");
    let e = err("dict x = [1];\noutput(x[2]);\n");
    assert!(e.message.contains("position 2"));
    let e = err("dict x = [1];\noutput(x[0.5]);\n");
    assert!(e.message.contains("whole number"));
    let e = err("dict x = [1];\noutput(x.add());\n");
    assert!(e.message.contains("takes 1 value"));
}

#[test]
fn plus_with_number_and_dictionary_does_not_mutate() {
    let out = run("dict x = [1];\nlet y = x + 2;\noutput(x, y);\n");
    assert_eq!(out, "[1] [1]2");
}

#[test]
fn no_trailing_newline_unless_requested() {
    assert_eq!(run("output(\"x\");\n"), "x");
    assert_eq!(run("output.nl(\"x\");\n"), "x\n");
}

#[test]
fn division_by_zero_and_domain_errors() {
    let e = err("output(1 / 0);\n");
    assert!(e.message.contains("divide by zero"));
    let e = err("output((-2) ** 0.5);\n");
    assert!(e.message.contains("power"));
    let e = err("output(1 ~/ 0);\n");
    assert!(e.message.contains("zero"));
}

#[test]
fn run_source_api_works() {
    let mut host = InMemoryHost::new();
    run_source("output(4 + 5);\n", &mut host, RunConfig::default()).unwrap();
    assert_eq!(host.stdout(), "9");
}

#[test]
fn crlf_syntax_error_line_is_reported() {
    let e = err("output(1);\r\nlet x = (1, 2);\r\n");
    assert_eq!(e.line, 2);
    let text = format!("{e}");
    assert!(text.contains("let x = (1, 2);"));
}

#[test]
fn short_circuit_avoids_runtime_error() {
    let out = run(
        "func explode():\n    return 1 / 0;\noutput(0 and explode());\noutput(\"|\");\noutput(\"yes\" or explode());\n",
    );
    assert_eq!(out, "0|yes");
}

#[test]
fn fused_return_shapes_keep_text_errors_and_suppression() {
    let e =
        err("func f(n):\n    if n < 2:\n        return n;\n    return n;\noutput.nl(f(\"x\"));\n");
    assert!(e.message.contains("compare a text with a"), "{}", e.message);

    let out = run("func join(a, b):\n    return a + b;\noutput.nl(join(\"tur\", \"tly\"));\n");
    assert_eq!(out, "turtly\n");

    let out = run(
        "func join(a, b):\n    return a + b;\nsuppress:\n    output.nl(join(true, true));\n    output(\"still here\");\n",
    );
    assert_eq!(out, "still here");
}

#[test]
fn whole_and_decimal_number_rules() {
    let out = run(
        "output(7 / 2, \"|\", 7 ~/ 2, \"|\", 7.0 ~/ 2, \"|\", 2 ** 3, \"|\", 2 ** -1);\noutput(\"|\");\noutput(3 == 3.0, \"|\", 3 != 3.0);\n",
    );
    assert_eq!(out, "3.5 | 3 | 3 | 8 | 0.5|true | false");
    let e = err("let x = 9223372036854775807;\noutput(x + 1);\n");
    assert!(e.message.contains("whole number"));
    assert!(e.message.contains("float("));
    let e = err("output(2 ** 200);\n");
    assert!(e.message.contains("power"));
    assert!(e.message.contains("float("));
}

#[test]
fn casts_follow_the_documented_cases() {
    let out = run(
        "output(int(3.9), \"|\", int(\"-7\"), \"|\", float(\"3.5\"), \"|\", float(2), \"|\", bool(\"false\"), \"|\", boolean(0));\n",
    );
    assert_eq!(out, "3 | -7 | 3.5 | 2 | true | false");
    let e = err("output(int(\"3.7\"));\n");
    assert!(e.message.contains("float(\"3.7\")"));
    let e = err("output(float(\"oops\"));\n");
    assert!(e.message.contains("decimal number"));
}

#[test]
fn colour_is_rejected_with_the_color_spelling() {
    let e = err("let colour = 1;\n");
    assert!(e.message.contains("color"));
    assert!(e.message.contains("colour"));
    let e = err("output(Colour);\n");
    assert!(e.message.contains("color"));
}

#[test]
fn plain_dictionary_names_and_methods() {
    let out = run(
        "dict x = [1, 2];\nx.add(3);\nx.remove(1);\noutput(x, \"|\", x.len(), \"|\", x.contains(2), \"|\", x.find(2), \"|\", x.count(2));\n",
    );
    assert_eq!(out, "[2, 3] | 2 | true | 1 | 1");
    let e = err("dict x = [1];\noutput(dict.x);\n");
    assert!(e.message.contains("plain"));
}

#[test]
fn text_methods_work_on_expressions() {
    let out = run(
        "output(\"hello world\".cap(), \"|\", \"hello world\".caps(), \"|\", \"AbC\".up(), \"|\", \"AbC\".low());\noutput(\"|\");\noutput(\"banana\".count(\"an\"), \"|\", \"banana\".find(\"na\"), \"|\", \"banana\".find(\"zz\"), \"|\", \"hello\".contains(\"ell\"), \"|\", \"hello\".len());\n",
    );
    assert_eq!(
        out,
        "Hello world | Hello World | ABC | abc|2 | 3 | -1 | true | 5"
    );
}

#[test]
fn random_picks_from_collections_and_bounds() {
    let out = run(
        "output(random(5, 5), \"|\", random(\"x\"), \"|\");\ndict x = [\"only\"];\noutput(random(x), \"|\", random(1.5, 1.5));\n",
    );
    assert_eq!(out, "5 | x |only | 1.5");
    let e = err("output(random([], 1));\n");
    assert!(e.message.contains("dictionary"));
}

#[test]
fn scope_reads_globals_hides_with_let_and_uses_global() {
    let out = run(
        "let score = 1;\nfunc read(): return score;\nfunc hide():\n    let score = 10;\n    return score;\nfunc bump():\n    global score\n    let score += 4;\noutput(read(), \"|\", hide(), \"|\");\nbump();\noutput(score);\n",
    );
    assert_eq!(out, "1 | 10 |5");
    let e = err("let score = 1;\nfunc bad():\n    let score += 4;\nbad();\n");
    assert!(e.message.contains("global score"));
    let e = err("func f():\n    output(x);\n    let x = 1;\nf();\n");
    assert!(e.message.contains("doesn't have a value yet"));
    let e = err("func f():\n    let x = 1;\nf();\noutput(x);\n");
    assert!(e.message.contains("don't know a variable"));
    let e = err("func f(x):\n    global x\n    return x;\n");
    assert!(e.message.contains("parameter"));
}

#[test]
fn named_and_default_arguments_are_checked() {
    let out = run(
        "func greet(name, punct=\"!\"): return name + punct;\noutput(greet(\"Ana\"), \"|\", greet(name=\"Bo\", punct=\"?\"), \"|\", greet(\"Cy\"));\n",
    );
    assert_eq!(out, "Ana! | Bo? | Cy!");
    let e = err("func f(a): return a;\noutput(f(a=1, a=2));\n");
    assert!(e.message.contains("more than once"));
    let e = err("func f(a): return a;\noutput(f(b=1));\n");
    assert!(e.message.contains("no parameter"));
    let e = err("func f(a): return a;\noutput(f());\n");
    assert!(e.message.contains("needs a value"));
    let e = err("func f(a): return a;\noutput(f(1, 2));\n");
    assert!(e.message.contains("takes 1 value"));
    let e = err("func f(a, b): return a;\noutput(f(a=1, 2));\n");
    assert!(e.message.contains("positional values before named"));
}

#[test]
fn match_and_case_follow_python_shape() {
    let out = run(
        "let x = 2.0;\nmatch x:\n    case 1:\n        output(\"one\");\n    case 2, 3:\n        output(\"two\");\n    case _:\n        output(\"other\");\n",
    );
    assert_eq!(out, "two");
    let out = run(
        "let match = \"b\";\nlet case = 1;\nmatch match:\n    case \"a\": output(\"a\");\n    case \"b\": output(\"b\");\n    case _: output(\"other\");\noutput(case);\n",
    );
    assert_eq!(out, "b1");
    let e = err(
        "let x = 1;\nmatch x:\n    case _:\n        output(1);\n    case 2:\n        output(2);\n",
    );
    assert!(e.message.contains("can never run"));
}

#[test]
fn one_line_compounds_allow_simple_statements_first() {
    let out = run("output(f(3)); func f(a): return a * 2\n");
    assert_eq!(out, "6");
    let out = run("let x = 1; if x == 1: output(\"yes\")\n");
    assert_eq!(out, "yes");
    let e = err("if true: if false: output(\"bad\")\n");
    assert!(e.message.contains("only simple statements"));
}

#[test]
fn membership_works_for_dictionaries_and_text() {
    let out = run(
        "dict x = [\"a\", 2];\noutput(\"a\" in x, \"|\", \"z\" not in x, \"|\", \"ell\" in \"hello\", \"|\", \"z\" not in \"hello\");\n",
    );
    assert_eq!(out, "true | true | true | true");
}

#[test]
fn cyclic_dictionaries_display_and_compare_without_crashing() {
    let out = run(
        "dict d = [];\nd.add(d);\noutput.nl(d);\ndict e = [];\ne.add(e);\noutput.nl(d == d, \"|\", d == e);\n",
    );
    assert_eq!(out, "[<cycle>]\ntrue | true\n");
    let out = run(
        "dict a = [\"x\"];\ndict b = [\"x\"];\ndict c = [\"y\"];\noutput.nl(a == b, \"|\", a == c);\n",
    );
    assert_eq!(out, "true | false\n");
    let out = run(
        "dict a = [1];\ndict b = [1];\na.add(a);\nb.add(b);\noutput.nl(a == b, \"|\", a == a);\n",
    );
    assert_eq!(out, "true | true\n");
}

#[test]
fn runtime_errors_include_the_turtly_call_stack() {
    let error = err(
        "func inner():\n    return 1 / 0;\nfunc outer():\n    return inner();\noutput.nl(outer());\n",
    );
    assert_eq!(error.line, 2);
    let frames: Vec<(&str, u32)> = error
        .stack
        .iter()
        .map(|frame| (frame.function.as_str(), frame.line))
        .collect();
    assert_eq!(
        frames,
        vec![("inner", 2), ("outer", 4), ("main program", 5)]
    );
    let text = error.to_string();
    assert!(text.contains("Turtly call stack:"));
    assert!(text.contains("  at inner (line 2)"));
    assert!(text.contains("  at outer (line 4)"));
    assert!(text.contains("  at main program (line 5)"));
    let top_level = err("output.nl(1 / 0);\n");
    assert!(top_level.stack.is_empty());
    assert!(!top_level.to_string().contains("Turtly call stack:"));
}

#[test]
fn deeply_nested_error_stacks_are_shortened_with_a_count() {
    let error = err(
        "func dive(n):\n    if n == 0:\n        return 1 / 0;\n    return dive(n - 1);\noutput.nl(dive(30));\n",
    );
    assert_eq!(error.stack.len(), 20);
    assert!(error.stack_omitted > 0);
    let text = error.to_string();
    assert!(text.contains("... and"));
    assert!(text.contains("more calls"));
}
