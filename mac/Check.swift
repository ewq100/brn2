import Foundation

@main @MainActor
struct Check {
    static func main() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: root) }
        let cli = URL(fileURLWithPath: CommandLine.arguments[1])
        let library = Library(cli: cli, folder: root)
        let file = root.appendingPathComponent("Delivery.md")
        try "22 November".write(to: file, atomically: true, encoding: .utf8)
        try library.importFile(file)
        try library.create("Reply", fromCurrent: true)
        library.edit("Keep the 22nd")
        try library.save()
        try "30 November".write(to: file, atomically: true, encoding: .utf8)
        try library.importFile(file)

        let other = Library(cli: cli, folder: root)
        try other.start()
        precondition(other.home.attention.map(\.key) == ["Reply"])
        try other.open("Reply")
        let comparison = try other.compare(other.draft.inputs[0])
        precondition(comparison.0 == "22 November" && comparison.1 == "30 November")
        other.edit("New date is 30 November")
        let reopened = Library(cli: cli, folder: root)
        try reopened.start()
        precondition(reopened.dirty && reopened.draft.text == "New date is 30 November")
        try reopened.save()
        precondition(reopened.home.attention.isEmpty)
        let exported = root.appendingPathComponent("copy.md")
        try reopened.export(to: exported)
        let copy = try String(contentsOf: exported, encoding: .utf8)
        precondition(copy == "New date is 30 November")
        reopened.edit("My pending version")
        let _: Receipt = try library.call(["save","Reply","2"], text:"Newer terminal edit")
        do {
            try reopened.save()
            fatalError("Overwrote newer edit")
        } catch { precondition(reopened.dirty) }
        let after = Library(cli: cli, folder: root)
        try after.start()
        precondition(after.draft.text == "My pending version")
        try after.saveCopy("Recovered")
        try after.open("Reply")
        precondition(after.draft.text == "Newer terminal edit")
        try after.open("Recovered")
        precondition(after.draft.text == "My pending version")
        print("Mac workspace passed import, comparison, draft recovery, export and conflict checks.")
    }
}
