use std::env;
use std::fs::{self, DirEntry, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use markdown_meta_parser::MetaData;

fn env_or(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

fn env_list(key: &str, default: &[&str]) -> Vec<String> {
    match env::var(key) {
        Ok(value) => value
            .split(',')
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect(),
        Err(_) => default.iter().map(|item| item.to_string()).collect(),
    }
}

fn main() {
    let notes = env_or("OBSIDIAN_EXPORT_NOTES", "/notes");
    let source = env::var("OBSIDIAN_EXPORT_SOURCE")
        .unwrap_or_else(|_| format!("{}/Sources/", notes.trim_end_matches('/')));
    let destination = env_or(
        "OBSIDIAN_EXPORT_DESTINATION",
        "/var/lib/obsidian_export/quartz/content/",
    );
    let destination_source = env::var("OBSIDIAN_EXPORT_DESTINATION_SOURCE")
        .unwrap_or_else(|_| format!("{}/attachments", destination.trim_end_matches('/')));

    let t = ExportTask {
        tags: env_list("OBSIDIAN_EXPORT_TAGS", &["uni", "shared"]),
        notes,
        exclude_notes_folders: env_list(
            "OBSIDIAN_EXPORT_EXCLUDE",
            &[".trash", ".obsidian", "Sources"],
        ),
        source,
        destination,
        destination_source,
        index_file: env_or("OBSIDIAN_EXPORT_INDEX_FILE", "uni Index.md"),
    };

    let path = Path::new(&t.destination);
    if !path.exists() {
        fs::create_dir_all(&t.destination).unwrap();
    } else {
        fs::remove_dir_all(path).unwrap();
        fs::create_dir(path).unwrap();
    }

    let path = Path::new(&t.destination_source);
    fs::create_dir(path).unwrap();
        
    let path = Path::new(&t.notes);
    let res = search_notes(&t, path);

    if res.is_err() {
        println!("Err: {}", res.unwrap_err());
    }
}

fn search_notes(t: &ExportTask, dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                if t.exclude_notes_folders.iter().any(|f| { path.ends_with(f) }) { 
                    continue;
                }

                search_notes(t, &path)?;
            } else {
                parse_tags(t, &entry)?;
            }
        }
    }
    Ok(())
}

fn parse_tags(t: &ExportTask, entry: &DirEntry) -> io::Result<()> {
    // println!("Processing entry: {:?}", entry);
    
    let path = entry.path();
    let file = File::open(&path);

    // println!("Parsing File: {}", path.to_str().unwrap());

    match file {
        Ok(mut file) => {
            let extension = path.extension();

            match extension {
                Some(str) => {
                    if str != "md" {
                        return Ok(());
                    }
                }
                None => {
                    println!("Cant read extension: {:?}", path);
                }
            }

            let mut buffer = Vec::new();
            let content = file.read_to_end(&mut buffer);
            match content {
                Ok(_) => {
                    //println!("  got {} bytes", sz);

                    let content = String::from_utf8(buffer).expect("Bytes should be valid utf8");
                                
                    let tags_index = content.find("tags:");
                    if let Some(tags_index) = tags_index {
                        let line_end = content[tags_index..].find("\n");

                        if let Some(line_end) = line_end {
                            let mut line_end = line_end + tags_index;

                            let tag_line = &content[(tags_index + 5)..line_end];
                                
                            //println!("Tag line: {:?}", tag_line);

                            let mut tags: Vec<&str> = tag_line.split([' ', ',']).filter(|tag| (*tag != "" && *tag != ":")).collect();
                                
                            if tags.is_empty() {

                                // Search for tags:
                                // - tag
                                // - sagfas
                                // - saf
                                if &content[tags_index..(tags_index + 5)] == "tags:" {
                                    let next_line_end_option = content[(line_end + 1)..].find("\n");
                                    
                                    if let Some(next_line_end) = next_line_end_option {
                                        let mut next_line_end = next_line_end + line_end + 1;

                                        loop {
                                            let minus_index = content[(line_end + 1)..next_line_end].find("-");

                                            if let Some(minus_index) = minus_index {
                                                let minus_index = minus_index + line_end + 1;

                                                tags.push(&content[(minus_index + 2)..next_line_end]);        
                                                
                                                let next_line_end_option = content[(next_line_end + 1)..].find("\n");
                                                if next_line_end_option.is_some() {
                                                    line_end = next_line_end;
                                                    next_line_end = next_line_end_option.unwrap() + next_line_end + 1;
                                                } else {
                                                    break;
                                                }
                                            } else {
                                                break;
                                            }
                                        }
                                        
                                    } else {
                                        //println!("No next line after tag: {:?}", path);
                                    }
                                }
                            }

                            let mut owned_tags = vec![];
                            for tag in tags {
                                let tag: String = tag.chars().filter(|c| (*c != '#' && *c != '\"' && *c != '[' && *c != ']')).collect();

                                // println!("Tag: {:?}", tag);

                                owned_tags.push(tag);
                            }

                            if !owned_tags.is_empty() {
                                copy_file(t, entry, content, &path, owned_tags)?;  
                            } else {
                                println!("No Tags: {:?}", path)
                            }

                        } else {  
                            println!("Tags found but not return statement: {:?}", path)
                        }
                    } else {
                        println!("No Tags: {:?}", path)
                    }
                }
                    Err(e) => {
                        println!("Read error: {:?}", e);
                    }
                }
            }
            Err(e) => {
                println!("Open error: {:?}", e);
            }
        }

    Ok(()) 
}

pub struct ExportTask {
    tags: Vec<String>,
    notes: String,
    exclude_notes_folders: Vec<String>,
    source: String,
    destination: String,
    destination_source: String,
    index_file: String,
}

fn copy_file(t: &ExportTask, entry: &DirEntry, content: String, path: &PathBuf, tags: Vec<String>) -> io::Result<()> { 
    let mut found = false;
    for tag in tags.iter() {
        for filter_tag in t.tags.iter() {
            if tag.contains(filter_tag) {
                found = true;
                break;
            }
        }
    }

    if !found {
        return Ok(());
    }

    let content = copy_attachments(t, content, path)?;
    let content = add_hard_line_breaks(content);
    
    let filename_os_string = entry.file_name(); 
    let mut filename = filename_os_string.to_str().expect(&format!("Cant parse filename: {:?}", path));
    if filename == t.index_file {
        filename = "index.md";
    }

    let new_path = Path::new(&t.destination).join(filename);
    fs::write(new_path, content.to_owned()).expect(&format!("Unable to write file: {:?}", path));

    Ok(())
}

/// Convert newlines to Markdown hard line breaks while leaving a leading YAML
/// frontmatter block untouched. Adding trailing spaces to the `---` fences
/// makes Quartz fail to strip the frontmatter, so it would be rendered again
/// as body text on top of the properties view.
fn add_hard_line_breaks(content: String) -> String {
    let frontmatter_end = frontmatter_len(&content);
    if frontmatter_end == 0 {
        return content.replace('\n', "  \n");
    }

    let (frontmatter, body) = content.split_at(frontmatter_end);
    format!("{}{}", frontmatter, body.replace('\n', "  \n"))
}

/// Byte length of a leading `---` YAML frontmatter block including its closing
/// delimiter line, or 0 if the document has no frontmatter.
fn frontmatter_len(content: &str) -> usize {
    let opening_end = match content.find('\n') {
        Some(index) => index + 1,
        None => return 0,
    };

    if content[..opening_end].trim_end() != "---" {
        return 0;
    }

    let mut offset = 0;
    for line in content[opening_end..].split_inclusive('\n') {
        let trimmed = line.trim_end();
        offset += line.len();
        if trimmed == "---" || trimmed == "..." {
            return opening_end + offset;
        }
    }

    0
}


fn copy_attachments(t: &ExportTask, content: String, path: &PathBuf) -> io::Result<String> {     
    
    let mut new_content = content.clone(); 
    for (start, _) in content.match_indices("[[") {
        let start = start + 2;
        let end = content[start..].find("]]");

        if end.is_none() {
            println!("{:?} has unclosed [[ at end", path);
            continue;
        }
        let end = end.unwrap() + start;

        let next_start = content[start..].find("[[");

        if next_start.is_some() && (next_start.unwrap() + start) < end {
            println!("{:?} has unclosed [[ ", path);
            continue;
        }
        
        let attachment = &content[start..end];
        let attachment = attachment.split('|').next().unwrap().trim();

        if attachment.is_empty() 
            || !attachment.contains(".")
            || attachment.chars().last().unwrap() == '.'
            || attachment.ends_with(".md") {
            continue;
        }

        let attachment = if attachment.ends_with(".excalidraw") {
            format!("{attachment}.md")
        } else {
            attachment.to_string()
        };

        let source_path = Path::new(&t.notes);
        let attachment_path = Path::new(&attachment);

        let res = find_attachment(source_path, attachment_path)?;
        if res.is_none() {
            println!("Attachment {:?} in {:?} not found.", attachment_path, path);
            continue;
        }
        let attachment_path = res.unwrap();
    
        let extension = attachment_path.extension().unwrap().to_str().unwrap();
        let stem = attachment_path.file_stem().unwrap().to_str().unwrap();
        let stem = stem.replace("~", "-");
        let stem = stem.replace(".", "-");

        let mut i = 0; 
        let mut new_path = format!("{}/{}-{}.{}", &t.destination_source, stem, i, extension);
        while fs::exists(&new_path)? {
            i += 1;
            new_path = format!("{}/{}-{}.{}", &t.destination_source, stem, i, extension);
        }
        
        fs::copy(&attachment_path, &new_path)?;

        new_content = new_content.replace(&attachment, &format!("{}-{}.{}", stem, i, extension));
    }

    Ok(new_content)
}

fn find_attachment(dir: &Path, sub_path: &Path) -> io::Result<Option<PathBuf>> {
    if dir.is_dir() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() { 
                let res = find_attachment(&path, sub_path)?;
                if res.is_some() {
                    return Ok(res);
                }
            } else {
                let path = entry.path();
                if path.ends_with(sub_path) {
                    return Ok(Some(path));
                }
            }
        }
    }
    Ok(None)
}

