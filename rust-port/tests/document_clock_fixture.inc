class ActionDuration {
	double duration;
	const double minDuration, maxDuration;
public:
	ActionDuration(double, double, double) noexcept;
	void AddSample(size_t, double) noexcept;
	double Duration() const noexcept;
	size_t ActionsInAllowedTime(double) const noexcept;
};
