#[path = "/var/folders/2z/sxns83r94vl0_5wj2vtzwf800000gn/T/durio48-spec-ml929gs6/data_area_instrumented.rs"]
mod data_area;
#[path = "/Users/nineofour/Durio-desktop/apps/desktop/src-tauri/src/store/startup.rs"]
mod startup;
fn main() {
let args: Vec<String> = std::env::args().collect();
let area = data_area::AppDataArea::acquire(std::path::Path::new(&args[1])).unwrap();
println!("previous={:?}",area.previous_exit());
let n: usize = args[2].parse().unwrap();
let sql = vec!["CREATE TABLE added(n INTEGER);";n];
let result=startup::open(&area,&sql).map(|(_,report)|report);
println!("result={:?}",result);
}
