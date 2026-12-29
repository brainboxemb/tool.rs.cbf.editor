//! Run Python with CBF inside this program.
//!
//! The program starts itself a second time with [`ARGUMENT`], and then does only this.
//!
//! ---
//! architecture: [ARCH-PROCESS-01, ARCH-PYTHON-01]

use rustpython_vm::{Interpreter, Settings, compiler::Mode};

/// The argument that turns this program into the process that runs a model.
pub const ARGUMENT: &str = "--run-model";

const SCRIPT: &str = include_str!("worker.py");
/// The path and the text of every Python file of CBF. `build.rs` writes this table.
const CBF_FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/cbf_files.rs"));
/// Python calls itself deeply, and the usual stack of Windows is only 1 MB.
const STACK: usize = 64 * 1024 * 1024;

/// Build the model that comes in on stdin, and return the exit code.
pub fn main() -> i32 {
    let python = std::thread::Builder::new().stack_size(STACK).spawn(run);
    match python.map(|thread| thread.join()) {
        Ok(Ok(code)) => code as i32,
        _ => 1,
    }
}

fn run() -> u32 {
    let mut settings = Settings::default();
    // Python on the computer of the user must not change what happens here.
    settings.isolated = true;
    settings.ignore_environment = true;
    settings.import_site = false;
    settings.user_site_directory = false;
    settings.safe_path = true;
    settings.write_bytecode = false;
    settings.install_signal_handlers = false;
    let builder = Interpreter::builder(settings);
    let modules = rustpython_stdlib::stdlib_module_defs(&builder.ctx);
    let python = builder
        .add_native_modules(&modules)
        .add_frozen_modules(rustpython_pylib::FROZEN_STDLIB)
        .build();
    python.run(|vm| {
        let files = vm.ctx.new_dict();
        for (name, text) in CBF_FILES {
            files.set_item(*name, vm.ctx.new_str(*text).into(), vm)?;
        }
        let scope = vm.new_scope_with_builtins();
        scope.globals.set_item("CBF_FILES", files.into(), vm)?;
        let code = vm
            .compile(SCRIPT, Mode::Exec, "worker.py")
            .map_err(|error| error.into_pyexception(vm, Some(SCRIPT)))?;
        vm.run_code_obj(code, scope).map(drop)
    })
}
