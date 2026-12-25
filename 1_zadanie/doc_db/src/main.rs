use doc_db::{doc, Database, DbResult, Document};
use std::fs;
use std::path::Path;

fn main() -> DbResult<()> {
    let db_path = "college_db.json";
    if Path::new(db_path).exists() {
        let _ = fs::remove_file(db_path);
    }

    println!("1. Создание БД и наполнение тестовыми данными (30 записей в 2 коллекциях)");
    {
        let mut db = Database::connect("College", db_path)?;
        db.create_collection("students")?;
        db.create_collection("courses")?;

        let mut students_batch: Vec<Document> = Vec::new();
        for i in 1..=15 {
            let group = if i % 2 == 0 { "РПО 25" } else { "РПО 26" };
            let math = 3 + (i % 3);
            let cs = 4 + (i % 2);
            students_batch.push(doc! {
                "_id" => format!("stud_{}", i),
                "name" => format!("Студент_{}", i),
                "age" => 18 + (i % 5),
                "group" => group,
                "active" => i != 15,
                "grades" => doc! {
                    "math" => math,
                    "cs" => cs
                }
            });
        }
        let inserted_students = db.insert_many("students", students_batch)?;
        println!("Добавлено студентов: {}", inserted_students.len());

        for i in 1..=15 {
            let id = db.insert_one(
                "courses",
                doc! {
                    "title" => format!("Курс №{}", i),
                    "credits" => 2 + (i % 4),
                    "department" => if i <= 8 { "CS" } else { "Math" }
                },
            )?;
            if i == 1 {
                println!("Пример автогенерированного _id курса: {}", id);
            }
        }
        println!("Всего курсов добавлено: 15");

        println!("\n2. Фильтрация (вложенные ключи, операторы >, <, !=), update и delete");
        let top_math = db.find("students", &doc! { "grades.math >" => 4, "group" => "РПО 25" })?;
        println!("Студенты РПО 25 с оценкой по математике > 4: {} чел.", top_math.len());

        let updated = db.update(
            "students",
            &doc! { "_id" => "stud_1" },
            &doc! { "age" => 25, "scholarship" => true },
        )?;
        println!("Обновлено записей (частичный update stud_1): {}", updated);

        let deleted = db.delete("students", &doc! { "active !=" => true })?;
        println!("Удалено неактивных студентов: {}", deleted);

        println!("\n3. Демонстрация индексации за O(1) и устойчивости к ошибкам");
        db.create_index("students", "group")?;
        let indexed_res = db.find("students", &doc! { "group" => "РПО 26" })?;
        println!("Найдено по индексу group='РПО 26': {} чел.", indexed_res.len());

        let err_missing = db.find("non_existent", &doc! {});
        println!("Тест несуществующей коллекции: {:?}", err_missing.unwrap_err());

        let err_dup = db.insert_one("students", doc! { "_id" => "stud_2", "name" => "Дубликат" });
        println!("Тест дубликата _id: {:?}", err_dup.unwrap_err());

        db.save()?;
        println!("\nСостояние атомарно сохранено в '{}'. Сеанс завершён.", db_path);
    }

    println!("\n4. Повторное открытие БД с диска");
    let reopened_db = Database::connect("College", db_path)?;
    let all_students = reopened_db.find("students", &doc! {})?;
    let all_courses = reopened_db.find("courses", &doc! {})?;
    let stud_1 = reopened_db.find("students", &doc! { "_id" => "stud_1" })?;

    println!("Студентов после перезапуска (было 15, удалили 1): {}", all_students.len());
    println!("Курсов после перезапуска: {}", all_courses.len());
    println!("Проверка частичного обновления stud_1: {:?}", stud_1[0]);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use doc_db::DbError;

    #[test]
    fn test_empty_file_resilience() {
        let tmp_path = "test_empty_db.json";
        fs::write(tmp_path, "   \n\t  ").unwrap();

        let db = Database::connect("EmptyTest", tmp_path).expect("Пустой файл не должен вызывать панику");
        assert!(db.list_collections().is_empty());

        let _ = fs::remove_file(tmp_path);
    }

    #[test]
    fn test_duplicate_id_and_missing_collection() {
        let tmp_path = "test_errors_db.json";
        let _ = fs::remove_file(tmp_path);

        let mut db = Database::connect("ErrTest", tmp_path).unwrap();
        assert_eq!(
            db.insert_one("unknown", doc! { "a" => 1 }),
            Err(DbError::CollectionNotFound("unknown".into()))
        );

        db.create_collection("users").unwrap();
        db.insert_one("users", doc! { "_id" => "u1", "age" => 20 }).unwrap();
        assert_eq!(
            db.insert_one("users", doc! { "_id" => "u1", "age" => 21 }),
            Err(DbError::DuplicateId("u1".into()))
        );

        let _ = fs::remove_file(tmp_path);
    }
}
