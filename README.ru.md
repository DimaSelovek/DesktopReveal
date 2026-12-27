<p align="center">
  <a href="README.md">English</a> · <a href="README.ru.md">Русский</a>
</p>

<div align="center">
  <img src="crates/desktop-reveal/assets/app-icon.png" width="104" alt="Иконка DesktopReveal">
  <h1>DesktopReveal</h1>
  <p>Показ рабочего стола в стиле macOS для Windows 11, написанный на Rust.</p>
  <a href="https://github.com/DimaSelovek/DesktopReveal/releases"><strong>Скачать для Windows x64</strong></a>
</div>

## Возможности

DesktopReveal показывает рабочий стол по клику на свободной области и возвращает те же окна по повторному клику. Работает отдельно от RustShell и не заменяет проводник.

- Обычный клик, Ctrl + клик или режим горячей клавиши. Опционально Ctrl + Alt + D.
- Плавный сдвиг окон к краям, настройка направления, длительности, отступа и лимита.
- Все мониторы или только основной; исключения процессов.
- Стек Rust / Win32 / DirectComposition, стеклянный интерфейс с упругими переключателями.
- Автозапуск, трей и защита полноэкранных игр.

## Установка

Скачайте ZIP для Windows x64 из Releases, распакуйте и запустите `DesktopReveal.exe`. Выберите нужные настройки и нажмите **Применить**. Установщик и права администратора не нужны. Исполняемый файл не подписан.

Дополнительная опция временно убирает двойную анимацию Windows и восстанавливает её после перехода. По умолчанию она выключена. Для устранения мигания последний кадр визуального перехода кратковременно хранится только в оперативной памяти и не записывается на диск или в сеть. Конфигурация: `%LOCALAPPDATA%\DesktopReveal\config.json`.

Для отключения уберите галочку «Включить твик» и нажмите «Применить». Для выхода используйте «Выйти». Автозапуск можно отключить в настройках.

## Сборка из исходников

Windows x64, Rust MSVC (1.90+), Visual Studio C++ Build Tools и Windows SDK:

```powershell
cargo test --release --locked -p desktop-reveal
cargo build --release --locked -p desktop-reveal
```

Исполняемый файл: `target/release/DesktopReveal.exe`. Исходники RustShell не требуются.

## Лицензия и авторы

DesktopReveal распространяется по лицензии GPL-3.0-only. См. [LICENSE](LICENSE) и [THIRD_PARTY.md](THIRD_PARTY.md). Использованы отдельные компоненты Smooth и WinRust с сохранением их исходных лицензий. Дизайн интерфейса — DimaSelovek; разработка при участии Astra и Gipitik.
