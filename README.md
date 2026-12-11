# BaoLo

Ứng dụng Zalo cho máy tính, viết bằng Rust, nhẹ máy hơn hẳn bản chính thức.

**BaoLo** là "bao lo": lo tất cả. Nhắn tin, gọi điện, gửi tệp, một app lo hết. Tên viết liền kiểu Zalo.

Mình làm BaoLo vì Zalo PC ăn RAM quá nhiều trong khi mình chỉ cần nhắn tin, gửi tệp và gọi điện. BaoLo không dùng Electron hay trình duyệt nhúng, nên lúc mới mở chỉ chiếm khoảng 200 MB RAM trên máy mình.

> **Đọc trước khi dùng.** BaoLo là ứng dụng không chính thức, không thuộc và không liên kết với VNG hay Zalo. Nó nói chuyện với máy chủ Zalo bằng giao thức không công khai, nên Zalo có thể hạn chế hoặc khóa tài khoản dùng nó. Hãy thử bằng tài khoản phụ trước, và tự chịu rủi ro khi dùng tài khoản chính.

## Tải về

Vào trang [Releases](https://github.com/giabaohb99/baolo/releases/latest) và tải `BaoLo-Setup-x64.exe` (Windows 10/11, 64-bit).

- Cài không cần quyền quản trị.
- Windows sẽ hiện cảnh báo SmartScreen vì file chưa có chữ ký số. Bấm **More info** rồi **Run anyway**.
- Bộ cài đã kèm sẵn ffmpeg, cài xong là xem video và gọi video được ngay.
- Mỗi bản phát hành có ghi mã SHA-256 để bạn đối chiếu file tải về.

Hiện mình chỉ build sẵn cho Windows. Mã nguồn chạy được trên Linux và macOS nếu bạn tự build.

## BaoLo làm được gì

- Nhắn tin cá nhân và nhóm, định dạng chữ, sticker, emoji, bình chọn, nhắc hẹn.
- Gửi và nhận ảnh, video, tệp; trình xem ảnh toàn màn hình có phóng to, xoay.
- Gọi thoại và gọi video 1:1, họp nhóm, chia sẻ màn hình.
- Đăng nhập bằng mã QR, đồng bộ lịch sử tin nhắn từ điện thoại.
- Tìm kiếm tin nhắn ngay trên máy, không cần mạng.
- Tùy chọn riêng tư: không gửi trạng thái đang soạn tin, đã nhận, đã xem; giữ lại tin nhắn đã thu hồi; ẩn hội thoại bằng mã PIN.
- Giao diện sáng, tối, hoặc theo hệ thống.
- Thông báo tin mới hiện popup và mặc định không kêu; bật âm báo trong Thiết lập → Âm thanh nếu muốn.

## Dùng hai tài khoản cùng lúc

Nếu bạn có hai tài khoản Zalo, ví dụ một cá nhân và một công việc, bấm vào ảnh đại diện của bạn rồi chọn **Mở tài khoản 2** (hoặc mở **BaoLo (tài khoản 2)** trong Start Menu), sau đó quét QR bằng tài khoản thứ hai. Hai cửa sổ chạy song song và cùng nhận tin; dữ liệu và phiên đăng nhập của mỗi tài khoản nằm riêng.

Lối tắt đó chỉ là `baolo.exe --profile 2`. BaoLo nhận `--profile 2` và `--profile 3`, không hơn.

## Dữ liệu của bạn

- Tin nhắn và phiên đăng nhập chỉ lưu trên máy bạn, ở `%APPDATA%\me.zalo.lite.unofficial`.
- Cơ sở dữ liệu được mã hóa bằng SQLCipher; khóa nằm trong Windows Credential Manager.
- BaoLo chỉ kết nối tới máy chủ của Zalo. Không có máy chủ nào của mình ở giữa, và app không tự cập nhật.
- Ngoại lệ duy nhất là trợ lý AI (mục dưới), mặc định tắt. Khi bạn tự bật, nội dung liên quan tới câu hỏi được gửi tới nhà cung cấp AI bạn chọn.

## Trợ lý AI (tùy chọn)

Bấm nút ✨ ở thanh bên trái để hỏi bằng lời, ví dụ "tìm tin nhắn nói về báo giá tháng này" hay "hôm nay nhóm công việc bàn gì". Trợ lý tự tìm và đọc dữ liệu trên máy rồi trả lời, kèm hội thoại, người gửi và thời gian để bạn kiểm tra lại.

- **Mặc định tắt.** Bạn tự nhập khóa API của Claude, ChatGPT (OpenAI) hoặc Gemini và tự đồng ý trước khi dùng. Khóa nằm trong kho khóa của hệ điều hành, không ghi ra tệp.
- **Dữ liệu gửi đi:** chỉ những tin nhắn và tệp mà trợ lý đọc để trả lời câu hỏi, kể cả tin người khác gửi cho bạn. Hội thoại ẩn bằng mã PIN không bao giờ được đưa cho AI.
- **Chỉ đọc:** trợ lý không gửi tin, không sửa, không xóa gì.
- **Claude có bốn mức:** Nhanh (Haiku 5.5), Thường (Sonnet 5.5), Khó (Opus 5.5), hoặc Tự động để app tự xếp mức theo câu hỏi. Chi phí tính vào tài khoản API của bạn.
- **Giới hạn:** mới đọc được tệp văn bản thuần (txt, csv, json…), chưa đọc Word, Excel, PDF hay ảnh. Với ChatGPT và Gemini bạn tự nhập tên mô hình.

## Ảnh cũ

Zalo chỉ giữ ảnh trên máy chủ một thời gian. Ảnh quá cũ sẽ báo "Không tải được ảnh".

Nếu máy bạn đang cài Zalo PC chính thức, BaoLo sẽ tự tìm lại những ảnh đó trong thư mục dữ liệu của Zalo PC (`%APPDATA%\ZaloData`) và hiện trong trình xem ảnh. BaoLo chỉ đọc, không sửa hay xóa gì ở đó. Vì vậy đừng gỡ Zalo PC nếu bạn còn muốn xem ảnh cũ.

## Cập nhật

BaoLo không tự cập nhật. Khi có bản mới, tải bộ cài mới ở trang Releases rồi cài đè lên; dữ liệu vẫn giữ nguyên.

Khi Zalo thay đổi phía máy chủ, BaoLo có thể hỏng một số tính năng cho tới khi có bản sửa.

## Tự build từ mã nguồn

Trên Windows cần: Rust (toolchain MSVC), Visual Studio Build Tools có C++, CMake, Strawberry Perl và NASM.

```powershell
cargo build --release --bin baolo
```

File chạy nằm ở `target\release\baolo.exe`. Để đóng gói bộ cài, cài Inno Setup 6 rồi chạy `ISCC.exe packaging\windows\baolo.iss`. Chi tiết cho từng hệ điều hành ở [docs/PACKAGING.md](docs/PACKAGING.md).

Chạy test:

```powershell
cargo test
```

## Nguồn gốc và giấy phép

BaoLo là bản fork của [Zalux](https://github.com/todo-laterx/zalux-r) do nhóm Zalux Contributors phát triển; gần như toàn bộ phần lõi là công sức của họ. So với bản gốc, Baolo:

- đổi tên và logo;
- tắt tự cập nhật;
- báo lỗi rõ ràng khi ảnh không tải được, thay vì hiện "đang tải" mãi;
- cho bấm ra vùng trống để đóng trình xem ảnh;
- lấy lại ảnh cũ từ dữ liệu Zalo PC trên máy;
- cho bôi đen sao chép cả những dòng có emoji ở đầu hoặc cuối;
- chạy song song hai tài khoản bằng hồ sơ thứ hai;
- thông báo Windows mang tên BaoLo, âm báo mặc định tắt;
- kèm ffmpeg trong bộ cài Windows;
- nút thả cảm xúc nhanh mặc định là tim;
- thêm trợ lý AI tùy chọn dùng khóa API của chính người dùng.

Mã nguồn phát hành theo giấy phép **GNU GPL v3.0** ([LICENSE](LICENSE)), giống bản gốc. Bạn được xem, sửa và phân phối lại, miễn là giữ mã nguồn mở theo cùng giấy phép. Bộ cài kèm ffmpeg bản của gyan.dev, cũng theo GPL v3.

BaoLo dành cho nhu cầu nhắn tin cá nhân hằng ngày. Dự án không nhận tính năng gửi tin hàng loạt hay nuôi tài khoản.
