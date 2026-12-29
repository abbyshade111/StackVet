// A small app that cannot start without its MongoDB. It runs in the MongoDB image, whose own shell is a Node with
// MongoDB's official client in it. Each request adds a document in a transaction, which only a MongoDB that is one of a
// group allows, and answers with how many there are.
const http = require("http");
db.createCollection("visits");
const visits = db.getMongo().startSession();
http.createServer(async (_, answer) => {
  await visits.withTransaction(async () => {
    await visits.getDatabase(db.getName()).visits.insertOne({ at: new Date() });
  });
  answer.end("mongodb " + (await db.visits.countDocuments()) + " in " + db.getName() + "\n");
}).listen(Number(process.env.PORT), "0.0.0.0");
// The shell ends with its script, and answers while it sleeps.
while (true) sleep(1000);
