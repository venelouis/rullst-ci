sudo apt-get install -y -q valgrind >/dev/null
git worktree add -q ../base HEAD~1 2>/dev/null || git worktree add -q ../base 79e581670
cat > /tmp/cost.rs <<'R'
#[derive(rullst_orm::Orm, Debug, Clone)]
#[orm(table = "notes", full_row_save)]
#[allow(dead_code)]
struct Note { id: i32, title: String }
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let count: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let _ = std::fs::remove_file("cost.db");
    rullst_orm::Orm::init_with_options("sqlite:cost.db?mode=rwc", 1, 10).await.unwrap();
    rullst_orm::Orm::raw("CREATE TABLE notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL)").execute().await.unwrap();
    let start = std::time::Instant::now();
    for _ in 0..count {
        Note::query().where_eq("title", "a").count().await.unwrap();
        rullst_orm::Orm::raw("SELECT 1").map_to::<(i64,)>().await.unwrap();
    }
    eprintln!("time per pair {} ns", start.elapsed().as_nanos() / count.max(1) as u128);
}
R
for side in base new; do
  dir=$PWD; [ $side = new ] || dir=$PWD/../base
  mkdir -p $dir/rullst-orm/examples; cp /tmp/cost.rs $dir/rullst-orm/examples/cost.rs
  (cd $dir && CARGO_TARGET_DIR=/tmp/t-$side cargo build -q --release -p rullst-orm --features drivers-all --example cost)
done
cd /tmp
for round in 1 2 3 4; do for side in new base base new; do echo "$side: $(/tmp/t-$side/release/examples/cost 20000 2>&1)"; done; done
for round in 1 2; do for side in base new; do
  for n in 500 2500; do valgrind --tool=callgrind --callgrind-out-file=/dev/null /tmp/t-$side/release/examples/cost $n 2>&1 | grep -o "Collected : .*" | tr -d ' ' | cut -d: -f2 > /tmp/ir-$n; done
  echo "$side: $(( ($(cat /tmp/ir-2500) - $(cat /tmp/ir-500)) / 2000 )) instructions per pair of queries"
done; done
