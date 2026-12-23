import SwiftUI
import UniformTypeIdentifiers

@main
struct Brain: App {
    var body: some Scene {
        Window("BRN 2", id: "workspace") {
            WorkspacePicker()
                .frame(minWidth: 850, minHeight: 520)
                .onAppear { NSApp.activate(ignoringOtherApps: true) }
        }
        .defaultSize(width: 1160, height: 750)
    }
}

struct WorkspacePicker: View {
    @State private var library: Library?
    @State private var error: String?
    private let cli = Bundle.main.resourceURL!.appendingPathComponent("brn2")

    var body: some View {
        if let library {
            Desk().environmentObject(library)
        } else {
            VStack(spacing: 22) {
                Image(systemName: "books.vertical.fill")
                    .font(.system(size: 44)).foregroundStyle(.teal)
                Text("BRN 2").font(.system(size: 40, weight: .semibold, design: .serif))
                Text("Keep notes, decisions and their sources together on this Mac.")
                    .foregroundStyle(.secondary)
                HStack(spacing: 14) {
                    Button("Try a sample") { sample() }
                    Button("Open workspace…") { choose() }
                        .buttonStyle(.borderedProminent).tint(.teal)
                        .keyboardShortcut(.defaultAction)
                }.controlSize(.large)
                if let error { Text(error).foregroundStyle(.red) }
            }
            .onAppear {
                if let location = ProcessInfo.processInfo.environment["BRN2_FOLDER"] {
                    library = Library(cli: cli, folder: URL(fileURLWithPath: location))
                }
            }
        }
    }

    private func choose() {
        let picker = NSOpenPanel()
        picker.canChooseDirectories = true
        picker.canChooseFiles = false
        picker.canCreateDirectories = true
        picker.prompt = "Open workspace"
        if picker.runModal() == .OK, let url = picker.url { library = Library(cli: cli, folder: url) }
    }

    private func sample() {
        do {
            let folder = FileManager.default.temporaryDirectory
                .appendingPathComponent(UUID().uuidString).appendingPathComponent("Sample")
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let demo = Library(cli: cli, folder: folder)
            let _: Receipt = try demo.call(["save","Delivery report","0"],
                text: "Delivery confirmed for 22 November. The receiving dock is booked.")
            let _: Receipt = try demo.call(["save","Supplier reply","0","--if-current","Delivery report","1"],
                text: "Hello,\n\nWe confirm delivery on 22 November. The receiving dock is booked.\n\nThank you,\nNorth Harbor")
            let _: Receipt = try demo.call(["save","Delivery report","1"],
                text: "Delivery moved to 30 November. The receiving dock reopens that morning.")
            let _: Receipt = try demo.call(["save","brief","0"],
                text: "North Harbor  /  November delivery\n\nThe delivery date changed after we drafted a reply.\n\nOpen Supplier reply under Attention to compare the two reports. Edit the unsent reply and save to clear the warning.\n\nThis workspace is a temporary sample. Nothing is sent.")
            library = demo
        } catch { self.error = error.localizedDescription }
    }
}

struct Evidence: View {
    @EnvironmentObject var library: Library
    let input: Input
    @State private var comparison: (String, String)?
    @State private var expanded = false

    var body: some View {
        DisclosureGroup(isExpanded: $expanded) {
            if let texts = comparison {
                if input.used != input.current {
                    excerpt("Used · revision \(input.used)", texts.0)
                }
                excerpt("Current · revision \(input.current)", texts.1)
            }
        } label: {
            Label(input.key, systemImage: input.used == input.current ? "doc.text" : "clock.arrow.circlepath")
                .font(.headline)
        }
        .onAppear { expanded = input.used != input.current }
        .onChange(of: expanded) { _, open in
            if open {
                do { comparison = try library.compare(input) }
                catch { library.error = error.localizedDescription }
            }
        }
    }

    private func excerpt(_ title: String, _ text: String) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.caption.weight(.semibold)).foregroundStyle(.secondary)
            Text(text).font(.body).lineSpacing(4).textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.vertical, 10)
    }
}

struct Desk: View {
    @EnvironmentObject var library: Library
    @State private var query = ""
    @State private var naming = false
    @State private var name = ""
    @State private var link = false
    @State private var discarding = false
    @State private var showEvidence = true
    @FocusState private var writing: Bool

    var body: some View {
        NavigationSplitView {
            VStack(spacing: 0) {
                TextField("Search notes", text: $query)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit { perform { try library.search(query) } }
                    .onChange(of: query) { _, value in if value.isEmpty { library.hits = nil } }
                    .padding(14)
                List {
                    if let matches = library.hits {
                        Section("Results") {
                            if matches.isEmpty { Text("No matches").foregroundStyle(.secondary) }
                            ForEach(matches) { row($0) }
                        }
                    } else {
                        if let brief = library.home.brief {
                            Section("Current work") { row(brief, icon: "bookmark") }
                        }
                        Section("Attention") {
                            if library.home.attention.isEmpty {
                                Label("All clear", systemImage: "checkmark.circle").foregroundStyle(.secondary)
                            }
                            ForEach(library.home.attention) { row($0, icon: "clock.arrow.circlepath") }
                        }
                        Section("Recent") {
                            ForEach(library.home.recent.filter { item in
                                item.key != "brief" && !library.home.attention.contains { $0.key == item.key }
                            }) { row($0) }
                        }
                    }
                }
                .listStyle(.sidebar)
                Divider()
                HStack {
                    Label(library.folder.lastPathComponent, systemImage: "folder").lineLimit(1)
                    Spacer()
                    Button { reload() } label: { Image(systemName: "arrow.clockwise") }
                        .buttonStyle(.plain).help("Reload workspace").disabled(library.dirty)
                }.foregroundStyle(.secondary).padding(14)
            }
            .navigationSplitViewColumnWidth(min: 200, ideal: 235, max: 320)
        } detail: {
            if library.draft.key.isEmpty {
                ContentUnavailableView {
                    Label("Start your workspace", systemImage: "books.vertical")
                } description: {
                    Text("Create a brief for current work or import a text file.")
                } actions: {
                    Button("Create brief") { perform { try library.create("brief", fromCurrent: false); writing = true } }
                    Button("Import text…") { chooseFile() }
                }
            } else {
                HStack(spacing: 0) {
                    document
                    if showEvidence && !library.draft.inputs.isEmpty {
                        Divider()
                        ScrollView {
                            VStack(alignment: .leading, spacing: 18) {
                                Text("Evidence").font(.title3.bold())
                                ForEach(library.draft.inputs) { input in
                                    Evidence(input: input)
                                        .id("\(input.key) \(input.used) \(input.current)")
                                    Divider()
                                }
                            }.padding(20)
                        }.frame(width: 300).background(.quaternary.opacity(0.35))
                    }
                }
            }
        }
        .tint(.teal)
        .onAppear { perform { try library.start() } }
        .toolbar {
            Button { newNote() } label: { Label("New note", systemImage: "square.and.pencil") }
                .keyboardShortcut("n").disabled(library.dirty)
            Button { chooseFile() } label: { Label("Import", systemImage: "square.and.arrow.down") }
                .disabled(library.dirty)
            Button { export() } label: { Label("Export", systemImage: "square.and.arrow.up") }
                .disabled(library.dirty || library.draft.key.isEmpty)
            Button { showEvidence.toggle() } label: { Label("Evidence", systemImage: "sidebar.right") }
                .disabled(library.draft.inputs.isEmpty)
        }
        .sheet(isPresented: $naming) { nameSheet }
        .alert("BRN 2", isPresented: Binding(get: { library.error != nil }, set: { if !$0 { library.error = nil } })) {
            Button("OK") { library.error = nil }
        } message: { Text(library.error ?? "") }
        .confirmationDialog("Discard unsaved changes?", isPresented: $discarding) {
            Button("Discard changes", role: .destructive) { perform { try library.discard() } }
        }
    }

    private func row(_ note: Receipt, icon: String = "doc.text") -> some View {
        Button {
            perform { try library.open(note.key); showEvidence = true }
        } label: {
            Label(note.key, systemImage: icon)
                .lineLimit(1).padding(.vertical, 6).padding(.horizontal, 7)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(library.draft.key == note.key ? Color.teal.opacity(0.17) : Color.clear,
                            in: RoundedRectangle(cornerRadius: 6))
                .contentShape(Rectangle())
        }.buttonStyle(.plain)
    }

    private var document: some View {
        VStack(alignment: .leading, spacing: 17) {
            HStack {
                Text(library.dirty ? "Working copy" : "Revision \(library.draft.revision)")
                    .foregroundStyle(.secondary)
                Spacer()
                if library.dirty {
                    Button("Discard") { discarding = true }.buttonStyle(.link)
                    Button("Save copy…") { newNote() }
                }
                Button(library.draft.stale ? "Save reviewed" : "Save") {
                    perform { try library.save(); query = "" }
                }
                .keyboardShortcut("s").buttonStyle(.borderedProminent)
                .disabled(!library.dirty || library.draft.text.isEmpty)
            }
            Text(library.draft.key).font(.system(size: 30, weight: .semibold)).lineLimit(2)
            if library.draft.stale {
                Button { showEvidence = true } label: {
                    Label("Evidence changed. Check the current sources before saving.", systemImage: "exclamationmark.triangle")
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(12).background(.orange.opacity(0.12), in: RoundedRectangle(cornerRadius: 8))
                }.buttonStyle(.plain)
            }
            Divider()
            TextEditor(text: Binding(get: { library.draft.text }, set: { library.edit($0) }))
                .id(library.draft.key).focused($writing)
                .font(.system(size: 18, design: .serif)).lineSpacing(6)
                .scrollContentBackground(.hidden)
        }.padding(28).frame(maxWidth: .infinity).background(.background)
    }

    private var nameSheet: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(library.dirty ? "Save an independent copy" : "New note").font(.title2.bold())
            TextField("Note name", text: $name)
            if !library.dirty && library.draft.revision > 0 {
                Toggle("Use \(library.draft.key) as evidence", isOn: $link)
            }
            HStack {
                Spacer()
                Button("Cancel") { naming = false }.keyboardShortcut(.cancelAction)
                Button(library.dirty ? "Save copy" : "Create") {
                    naming = false
                    perform {
                        if library.dirty { try library.saveCopy(name) }
                        else { try library.create(name, fromCurrent: link) }
                        query = ""
                        showEvidence = true
                        writing = true
                    }
                }.keyboardShortcut(.defaultAction).disabled(name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }.padding(24).frame(width: 386)
    }

    private func perform(_ action: () throws -> Void) {
        do { try action() } catch { library.error = error.localizedDescription }
    }

    private func reload() {
        perform {
            library.home = try library.call(["resume"])
            if !library.draft.key.isEmpty { try library.open(library.draft.key) }
            else { try library.start() }
            try library.search(query)
        }
    }

    private func newNote() { name = ""; link = false; naming = true }

    private func chooseFile() {
        let picker = NSOpenPanel()
        picker.allowedContentTypes = [.plainText, UTType(filenameExtension: "md") ?? .text]
        if picker.runModal() == .OK, let url = picker.url {
            perform { try library.importFile(url); query = "" }
        }
    }

    private func export() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = library.draft.key + ".md"
        if panel.runModal() == .OK, let url = panel.url { perform { try library.export(to: url) } }
    }
}
