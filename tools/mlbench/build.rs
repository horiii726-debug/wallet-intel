// link the official XGBoost library built with CUDA in /workspace/ml_tools/xgboost/xgboost/lib
fn main() {
    let lib = "/workspace/ml_tools/xgboost/xgboost/lib";
    println!("cargo:rustc-link-search=native={lib}");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{lib}");
}
