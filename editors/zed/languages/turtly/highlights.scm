[
  "let"
  "const"
  "global"
  "func"
  "record"
  "enum"
  "if"
  "elif"
  "else"
  "while"
  "for"
  "return"
  "break"
  "continue"
  "pass"
  "stop"
  "suppress"
  "try"
  "catch"
  "import"
  "export"
  "match"
  "case"
  "and"
  "or"
  "not"
  "in"
  "as"
] @keyword

[
  "true"
  "false"
  "null"
] @constant.builtin

(comment) @comment

(string) @string
(number) @number

(function_definition
  name: (identifier) @function)

(call
  function: (identifier) @function.call)

(identifier) @variable
