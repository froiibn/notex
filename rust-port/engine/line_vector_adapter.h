// Native class layout/vtable, Partitioning access and exception transport only.
using NotexLineVectorCall = bool (*)(void *,int,Sci::Position,Sci::Position,const Sci::Position *,size_t,Sci::Position *) noexcept;
struct NotexLineVectorResult {Sci::Position value;int active;int reserved;};
extern "C" NotexLineVectorResult notex_cell_line_vector(void *,NotexLineVectorCall,int,Sci::Line,Sci::Position,Sci::Position,int,int,bool,bool,const Sci::Position *,size_t) noexcept;

template <typename POS>
class LineVector : public ILineVector {
	static constexpr size_t initialSize = 0x100;
	Partitioning<POS> starts{initialSize};
	PerLine *perLine {};
	LineStartIndex<POS> startsUTF16;
	LineStartIndex<POS> startsUTF32;
	LineCharacterIndexType activeIndices = LineCharacterIndexType::None;
	static constexpr POS pos_cast(Sci::Position position) noexcept {return static_cast<POS>(position);}
	static constexpr Sci::Line line_from_pos_cast(POS line) noexcept {return static_cast<Sci::Line>(line);}
	struct Context {LineVector *owner; std::exception_ptr failure;};
	static bool Native(void *opaque,int operation,Sci::Position a,Sci::Position b,const Sci::Position *positions,size_t count,Sci::Position *result) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		if (context.failure) return false;
		try {
			auto &self = *context.owner;
			switch (operation) {
			case 0:self.starts.DeleteAll();break;
			case 1:self.perLine->Init();break;
			case 2:self.startsUTF32.starts.DeleteAll();break;
			case 3:self.startsUTF16.starts.DeleteAll();break;
			case 4:self.starts.InsertPartition(pos_cast(a),pos_cast(b));break;
			case 5:
				if constexpr (std::is_convertible_v<Sci::Position *,POS *>) self.starts.InsertPartitions(pos_cast(a),positions,count);
				else self.starts.InsertPartitionsWithCast(pos_cast(a),positions,count);
				break;
			case 6:self.startsUTF32.InsertLines(a,b);break;
			case 7:self.startsUTF16.InsertLines(a,b);break;
			case 8:self.perLine->InsertLine(a);break;
			case 9:self.perLine->InsertLines(a,b);break;
			case 10:self.starts.RemovePartition(pos_cast(a));break;
			case 11:self.startsUTF32.starts.RemovePartition(pos_cast(a));break;
			case 12:self.startsUTF16.starts.RemovePartition(pos_cast(a));break;
			case 13:self.perLine->RemoveLine(a);break;
			case 14:*result = self.starts.Partitions();break;
			case 15:self.starts.ReAllocate(a);break;
			case 16:self.startsUTF32.AllocateLines(a);break;
			case 17:self.startsUTF16.AllocateLines(a);break;
			case 18:self.startsUTF32.starts.InsertText(pos_cast(a),pos_cast(b));break;
			case 19:self.startsUTF16.starts.InsertText(pos_cast(a),pos_cast(b));break;
			case 20:
				assert(self.startsUTF32.starts.Partitions() == self.starts.Partitions());
				self.startsUTF32.SetLineWidth(a,b);break;
			case 21:
				assert(self.startsUTF16.starts.Partitions() == self.starts.Partitions());
				self.startsUTF16.SetLineWidth(a,b);break;
			case 22:self.startsUTF32.Allocate(a);assert(self.startsUTF32.starts.Partitions()==self.starts.Partitions());break;
			case 23:self.startsUTF16.Allocate(a);assert(self.startsUTF16.starts.Partitions()==self.starts.Partitions());break;
			case 24:self.startsUTF32.Release();break;
			case 25:self.startsUTF16.Release();break;
			case 26:*result = self.startsUTF32.refCount;break;
			case 27:*result = self.startsUTF16.refCount;break;
			case 28:*result = self.startsUTF32.starts.PositionFromPartition(pos_cast(a));break;
			case 29:*result = self.startsUTF16.starts.PositionFromPartition(pos_cast(a));break;
			case 30:*result = self.startsUTF32.starts.PartitionFromPosition(pos_cast(a));break;
			case 31:*result = self.startsUTF16.starts.PartitionFromPosition(pos_cast(a));break;
			}
			return true;
		} catch (...) {context.failure = std::current_exception(); return false;}
	}
	NotexLineVectorResult Run(int operation,Sci::Line line=0,Sci::Position value=0,Sci::Position extra=0,int request=0,bool lineStart=false,const Sci::Position *positions=nullptr,size_t count=0) {
		Context context{this,{}};
		const auto result = notex_cell_line_vector(&context,Native,operation,line,value,extra,request,static_cast<int>(activeIndices),perLine!=nullptr,lineStart,positions,count);
		if (operation==7 || operation==8) activeIndices = static_cast<LineCharacterIndexType>(result.active);
		if (context.failure) std::rethrow_exception(context.failure);
		return result;
	}
public:
	void Init() override {Run(0);}
	void SetPerLine(PerLine *pl) noexcept override {perLine = pl;}
	void InsertText(Sci::Line line,Sci::Position delta) noexcept override {starts.InsertText(pos_cast(line),pos_cast(delta));}
	void InsertLine(Sci::Line line,Sci::Position position,bool lineStart) override {Run(1,line,position,0,0,lineStart);}
	void InsertLines(Sci::Line line,const Sci::Position *positions,size_t lines,bool lineStart) override {Run(2,line,0,0,0,lineStart,positions,lines);}
	void SetLineStart(Sci::Line line,Sci::Position position) noexcept override {starts.SetPartitionStartPosition(pos_cast(line),pos_cast(position));}
	void RemoveLine(Sci::Line line) override {Run(3,line);}
	[[nodiscard]] Sci::Line Lines() const noexcept override {return line_from_pos_cast(starts.Partitions());}
	void AllocateLines(Sci::Line lines) override {Run(4,lines);}
	[[nodiscard]] Sci::Line LineFromPosition(Sci::Position pos) const noexcept override {return line_from_pos_cast(starts.PartitionFromPosition(pos_cast(pos)));}
	[[nodiscard]] Sci::Position LineStart(Sci::Line line) const noexcept override {return starts.PositionFromPartition(pos_cast(line));}
	void InsertCharacters(Sci::Line line,CountWidths delta) noexcept override {Run(5,line,delta.countBasePlane,delta.countOtherPlanes);}
	void SetLineCharactersWidth(Sci::Line line,CountWidths width) noexcept override {Run(6,line,width.countBasePlane,width.countOtherPlanes);}
	[[nodiscard]] LineCharacterIndexType LineCharacterIndex() const noexcept override {return activeIndices;}
	bool AllocateLineCharacterIndex(LineCharacterIndexType index,Sci::Line lines) override {return Run(7,lines,0,0,static_cast<int>(index)).value!=0;}
	bool ReleaseLineCharacterIndex(LineCharacterIndexType index) override {return Run(8,0,0,0,static_cast<int>(index)).value!=0;}
	[[nodiscard]] Sci::Position IndexLineStart(Sci::Line line,LineCharacterIndexType index) const noexcept override {return const_cast<LineVector *>(this)->Run(9,line,0,0,static_cast<int>(index)).value;}
	[[nodiscard]] Sci::Line LineFromPositionIndex(Sci::Position pos,LineCharacterIndexType index) const noexcept override {return const_cast<LineVector *>(this)->Run(10,pos,0,0,static_cast<int>(index)).value;}
};
