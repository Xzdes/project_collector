use std::env;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;
use ignore::WalkBuilder;

// --- КОНФИГУРАЦИЯ ---
// Список расширений файлов, которые мы хотим включить в итоговый файл.
// Утилита будет включать только файлы с этими расширениями (после фильтрации по .gitignore).
const INCLUDED_EXTENSIONS: &[&str] = &["rs", "toml", "lock", "md", "sql", "yml", "yaml", "json", "js", "html", "css", "ts", "py"];

// Список конкретных имен файлов, которые нужно включать всегда, независимо от их расширения.
const INCLUDED_FILENAMES: &[&str] = &["build.rs", "Dockerfile", ".env.example"];

/// Главная функция программы.
fn main() -> io::Result<()> {
    // 1. Определяем путь к проекту из аргументов командной строки.
    // Если аргумент не передан, используется текущая директория ".".
    let args: Vec<String> = env::args().collect();
    let project_path_str = args.get(1).map(String::as_str).unwrap_or(".");
    
    let project_path = match Path::new(project_path_str).canonicalize() {
        Ok(path) => path,
        Err(e) => {
            eprintln!("ОШИБКА: Не удалось найти указанный путь '{}'. {}", project_path_str, e);
            // Завершаем программу с кодом ошибки
            return Err(e);
        }
    };

    println!("Сканирую проект в '{}', учитывая правила из .gitignore...", project_path.display());

    // 2. Определяем имя выходного файла на основе имени папки проекта.
    let project_name = project_path.file_name().unwrap_or_default().to_str().unwrap_or("project");
    let output_filename = format!("{}_snapshot.txt", project_name);
    let mut output_file = BufWriter::new(File::create(&output_filename)?);

    let mut file_count = 0;

    // 3. Создаем "обходчик" директорий с помощью WalkBuilder из крейта `ignore`.
    // Он автоматически найдет и применит правила из всех .gitignore файлов в проекте.
    let walker = WalkBuilder::new(&project_path).build();

    // 4. Итерируемся по всем найденным файлам и директориям.
    for result in walker {
        let entry = match result {
            Ok(entry) => entry,
            Err(e) => {
                eprintln!("ОШИБКА: Не удалось обработать путь: {}", e);
                continue; // Пропускаем этот файл и переходим к следующему
            }
        };

        // Пропускаем директории, нас интересуют только файлы.
        if !entry.file_type().map_or(false, |ft| ft.is_file()) {
            continue;
        }

        let path = entry.path();

        // После того как `ignore` отфильтровал всё по .gitignore,
        // мы применяем наш собственный фильтр по расширениям и именам.
        if should_include_file(path) {
            // Получаем относительный путь, чтобы в итоговом файле была структура вида "src/main.rs"
            let relative_path = path.strip_prefix(&project_path).unwrap_or(path);
            append_file_content(&mut output_file, relative_path, path)?;
            file_count += 1;
        }
    }

    println!(
        "\nГотово! {} файлов было собрано в один файл: {}",
        file_count, output_filename
    );

    Ok(())
}

/// Проверяет, нужно ли включать файл в итоговый бандл по нашим правилам.
/// Эта функция вызывается ПОСЛЕ того, как крейт `ignore` уже отфильтровал файлы по .gitignore.
fn should_include_file(path: &Path) -> bool {
    // Проверяем, есть ли имя файла в нашем списке обязательных имен.
    if let Some(filename) = path.file_name().and_then(|f| f.to_str()) {
        if INCLUDED_FILENAMES.contains(&filename) {
            return true;
        }
    }

    // Проверяем, есть ли расширение файла в нашем списке разрешенных расширений.
    path.extension()
        .and_then(|e| e.to_str())
        .map_or(false, |ext| INCLUDED_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
}

/// Добавляет заголовок (имя файла) и его содержимое в итоговый файл.
fn append_file_content(writer: &mut impl Write, relative_path: &Path, full_path: &Path) -> io::Result<()> {
    // Приводим путь к универсальному виду со слэшами "/"
    let path_str = relative_path.to_str().unwrap_or("invalid_path").replace('\\', "/");
    
    writeln!(writer, "--- Файл: {} ---", path_str)?;
    
    // Пытаемся прочитать содержимое файла.
    match fs::read_to_string(full_path) {
        Ok(content) => writeln!(writer, "{}\n", content)?, // Если успешно, пишем его в итоговый файл.
        Err(e) => writeln!(writer, "Не удалось прочитать файл (возможно, не UTF-8): {}\n", e)?, // Если ошибка, сообщаем об этом.
    }
    
    Ok(())
}