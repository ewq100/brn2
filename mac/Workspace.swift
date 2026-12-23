import Foundation
import Combine

struct Receipt: Codable, Identifiable {
    var key: String
    var revision: Int
    var id: String { key }
}

struct Home: Decodable {
    var attention: [Receipt] = []
    var recent: [Receipt] = []
    var brief: Receipt?
}

struct Input: Codable, Identifiable {
    let key: String
    let used: Int
    let current: Int
    var id: String { key }
}

struct Draft: Codable {
    var key = ""
    var revision = 0
    var text = ""
    var inputs: [Input] = []
    var stale: Bool { inputs.contains { $0.used != $0.current } }
}

private struct Note: Decodable { let revision: Int; let text: String }
private struct Sources: Decodable { let inputs: [Input] }
private struct Search: Decodable { let matches: [Receipt] }
private struct Problem: Decodable, LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

// SQLite, revision checks and the source of every save stay in the CLI.
@MainActor
final class Library: ObservableObject {
    let cli: URL
    let folder: URL
    @Published var home = Home()
    @Published var draft = Draft()
    @Published var dirty = false
    @Published var error: String?
    @Published var hits: [Receipt]?
    private var recovery: URL { folder.appendingPathComponent(".brn2-draft.json") }

    init(cli: URL, folder: URL) {
        self.cli = cli
        self.folder = folder
    }

    func call<T: Decodable>(_ args: [String], text: String? = nil) throws -> T {
        let task = Process()
        task.executableURL = cli
        task.arguments = ["--data-dir", folder.path] + args
        let output = Pipe()
        task.standardOutput = output
        task.standardError = output
        let input = Pipe()
        task.standardInput = input
        try task.run()
        if let text { try input.fileHandleForWriting.write(contentsOf: Data(text.utf8)) }
        try input.fileHandleForWriting.close()
        let data = output.fileHandleForReading.readDataToEndOfFile()
        task.waitUntilExit()
        if task.terminationStatus != 0 {
            throw try JSONDecoder().decode(Problem.self, from: data)
        }
        return try JSONDecoder().decode(T.self, from: data)
    }

    func start() throws {
        home = try call(["resume"])
        if FileManager.default.fileExists(atPath: recovery.path) {
            draft = try JSONDecoder().decode(Draft.self, from: Data(contentsOf: recovery))
            dirty = true
        } else if let first = home.brief ?? home.attention.first ?? home.recent.first {
            try open(first.key)
        }
    }

    func search(_ query: String) throws {
        let term = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if term.isEmpty { hits = nil; return }
        let result: Search = try call(["search", term])
        hits = result.matches
    }

    func noteText(_ key: String, _ revision: Int) throws -> String {
        let note: Note = try call(["read", key, String(revision)])
        return note.text
    }

    func compare(_ input: Input) throws -> (String, String) {
        try (noteText(input.key, input.used), noteText(input.key, input.current))
    }

    private func requireClean() throws {
        if dirty { throw Problem(message: "Save or discard this draft before switching notes.") }
    }

    func open(_ key: String) throws {
        try requireClean()
        let note: Note = try call(["read", key])
        let sources: Sources = try call(["sources", key, String(note.revision)])
        draft = Draft(key: key, revision: note.revision, text: note.text, inputs: sources.inputs)
    }

    func edit(_ text: String) {
        draft.text = text
        dirty = true
        do {
            try JSONEncoder().encode(draft).write(to: recovery, options: .atomic)
        } catch { self.error = "Unable to keep a recovery copy. " + error.localizedDescription }
    }

    func create(_ name: String, fromCurrent: Bool) throws {
        try requireClean()
        let key = try newKey(name)
        var inputs: [Input] = []
        if fromCurrent && draft.revision > 0 {
            inputs = [Input(key: draft.key, used: draft.revision, current: draft.revision)]
        }
        draft = Draft(key: key, inputs: inputs)
        edit("")
    }

    private func newKey(_ name: String) throws -> String {
        let key = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !key.isEmpty else { throw Problem(message: "Enter a note name.") }
        let existing: Search = try call(["search", key])
        guard !existing.matches.contains(where: { $0.key == key }) else {
            throw Problem(message: "A note with that name already exists.")
        }
        return key
    }

    func save() throws {
        var args = ["save", draft.key, String(draft.revision)]
        for source in draft.inputs {
            args += ["--if-current", source.key, String(source.current)]
        }
        let saved: Receipt = try call(args, text: draft.text)
        try finish(saved.key)
    }

    func saveCopy(_ name: String) throws {
        let saved: Receipt = try call(["save", newKey(name), "0"], text: draft.text)
        try finish(saved.key)
    }

    func discard() throws {
        try finish(draft.revision == 0 ? nil : draft.key)
    }

    private func finish(_ key: String?) throws {
        if FileManager.default.fileExists(atPath: recovery.path) {
            try FileManager.default.removeItem(at: recovery)
        }
        dirty = false
        draft = Draft()
        if let key {
            home = try call(["resume"])
            try open(key)
        } else { try start() }
    }

    func importFile(_ file: URL) throws {
        try requireClean()
        let saved: Receipt = try call(["import", file.deletingPathExtension().lastPathComponent, file.path])
        home = try call(["resume"])
        try open(saved.key)
    }

    func export(to url: URL) throws {
        try requireClean()
        let _: Receipt = try call(["export", draft.key, url.path, String(draft.revision)])
    }
}
