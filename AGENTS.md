# Instructions for agents

When debugging a lifted program, build it with `binlift build -O none`: nothing
is optimised, so each round of edit, build and run is much quicker, and stack
traces and crashes stay close to the source. Use the default (`-O 2`) or
`-O max` only to measure speed or to hand the program to someone.

Build scripts in a lifted directory take the same flags directly, for example
`./build.sh program -O0`.
