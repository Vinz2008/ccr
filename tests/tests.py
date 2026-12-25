import os
import subprocess
import sys
import re

from yaspin import yaspin

tests_dir = "./tests"

is_release_mode = False

total_tests = 0
passed_tests = 0

ccr_additional_flags = {
    re.compile("test_optimizer[0-9]*.c"): "-O1",
}

def has_crashed(return_code : int) -> bool:
    return return_code < 0

# TODO : align all the checks and crosses (better printing)

def lookup_additional_flags(test_file : str) -> (str | None):
    for pat, val in ccr_additional_flags.items():
        if pat.fullmatch(test_file):
            return val
    return None


def run_test(test_file : str, should_fail : bool):
    global total_tests, passed_tests, is_release_mode
    if is_release_mode:
        ccr_path = "target/release/ccr"
    else:
        ccr_path = "target/debug/ccr"
    total_tests += 1
    print(f"running {test_file} : ", end='', flush=True)
    flags = ""
    additional_flags = lookup_additional_flags(test_file)
    if additional_flags != None:
        flags = additional_flags
    
    output_file = f"{tests_dir}/a.out"
    cmd = f"{ccr_path} {tests_dir}/{test_file} -o {output_file} {flags}"
    # TODO : also pipe stderr separately and only print it if error

    stderr = None
    if should_fail:
        stderr = subprocess.STDOUT
    pipe = subprocess.Popen(cmd, shell=True, stdout=subprocess.PIPE, stderr=stderr)
    out_stdout, _ = pipe.communicate()
    return_code = pipe.returncode

    compiler_succeeded = return_code == 0

    running_a_out_succeeded = True
    if not should_fail:
        pipe = subprocess.Popen(output_file, shell=True, stdout=subprocess.PIPE)
        out_stdout, _ = pipe.communicate()
        a_out_return_code = pipe.returncode
        running_a_out_succeeded = not has_crashed(a_out_return_code)

    succeeded = ((should_fail and not compiler_succeeded) or (not should_fail and compiler_succeeded)) and running_a_out_succeeded
    if succeeded:
        passed_tests += 1
        print("✅")
    else:
        print("❌")

def rebuild_compiler():
    global is_release_mode
    cmd = "cargo build"
    if is_release_mode:
        cmd += " --release"
    with yaspin(text = "building compiler", color="blue") as sp:
        pipe = subprocess.Popen(cmd, shell=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        out, _ = pipe.communicate()
        if pipe.returncode != 0:
            sys.exit(f"failed when building the compiler :\n {out.decode("utf-8", errors="replace")}")

for i in range(1, len(sys.argv)):
    arg = sys.argv[i]
    if arg == "--release":
        is_release_mode = True

rebuild_compiler()
test_files = list(filter(lambda f : f.startswith("test_") and f.endswith(".c"), os.listdir(path = './tests')))
test_files_fail = list(filter(lambda f : f.startswith("err_") and f.endswith(".c"), os.listdir(path = './tests')))

test_files.sort()
test_files_fail.sort()

for test_file in test_files:
    run_test(test_file, False)

for test_file in test_files_fail:
    run_test(test_file, True)

print(f"{passed_tests}/{total_tests} passed")